// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(feature = "backend")]

//! Compile bounded, side-effect-free integer loop regions. No VM pointers,
//! callbacks or object handles cross the native boundary.
use cranelift_codegen::ir::{
    AbiParam, Block, InstBuilder, MemFlagsData, UserFuncName, Value, condcodes::IntCC as C, types,
};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{Module, default_libcall_names};
use pyrs_bytecode::{Instruction as I, Op};

pub const SLOTS: usize = 64;
const STACK: usize = 16;
const LIMIT: usize = 192;

struct Region {
    depths: Vec<usize>,
    slots: Vec<usize>,
}

// Accept a single backward edge, forward branches with identical stack
// heights at joins, and a single exit with no outstanding operands.
fn validate(code: &[I], start: usize, end: usize) -> Option<Region> {
    if start >= end || end - start > LIMIT || !matches!(code.get(end),Some(I::Jump(p)) if *p==start)
    {
        return None;
    }
    let mut heights = vec![None; end - start + 2];
    heights[0] = Some(0usize);
    let mut slots = vec![];
    for pc in start..=end {
        let d = heights[pc - start]?;
        let mut edge = |target: usize, depth: usize| -> Option<()> {
            if target < start || target > end + 1 || depth > STACK || (target <= pc && pc != end) {
                return None;
            }
            let known = heights[target - start].get_or_insert(depth);
            (*known == depth).then_some(())
        };
        match code[pc] {
            I::Local(i) | I::SetLocal(i) => {
                if i >= SLOTS {
                    return None;
                }
                if !slots.contains(&i) {
                    slots.push(i)
                }
                edge(
                    pc + 1,
                    if matches!(code[pc], I::Local(_)) {
                        d + 1
                    } else {
                        d.checked_sub(1)?
                    },
                )?;
            }
            I::Small(_) => edge(pc + 1, d + 1)?,
            I::Binary(op) if d >= 2 => {
                match op {
                    Op::Pow | Op::Div => return None,
                    Op::Eq | Op::Ne | Op::Ge | Op::Gt | Op::Le | Op::Lt
                        if !matches!(code[pc + 1], I::JumpFalse(_)) =>
                    {
                        return None;
                    }
                    _ => {}
                }
                edge(pc + 1, d - 1)?;
            }
            I::JumpFalse(target) if d > 0 => {
                edge(target, d - 1)?;
                edge(pc + 1, d - 1)?
            }
            I::Jump(target) => edge(target, d)?,
            _ => return None,
        }
    }
    if heights.pop() != Some(Some(0)) || slots.is_empty() {
        return None;
    }
    Some(Region {
        depths: heights.into_iter().collect::<Option<_>>()?,
        slots,
    })
}

fn guard(b: &mut FunctionBuilder, fail: Block, bad: Value) {
    let ok = b.create_block();
    b.ins().brif(bad, fail, &[], ok, &[]);
    b.switch_to_block(ok);
}
fn arithmetic(b: &mut FunctionBuilder, op: Op, a: Value, r: Value, fail: Block) -> Option<Value> {
    Some(match op {
        Op::Add | Op::Mul | Op::Sub => {
            let (n, overflow) = match op {
                Op::Add => b.ins().sadd_overflow(a, r),
                Op::Sub => b.ins().ssub_overflow(a, r),
                _ => b.ins().smul_overflow(a, r),
            };
            guard(b, fail, overflow);
            n
        }
        Op::BitAnd => b.ins().band(a, r),
        Op::RShift => {
            let bad = b.ins().icmp_imm_u(C::UnsignedGreaterThan, r, 63);
            guard(b, fail, bad);
            b.ins().sshr(a, r)
        }
        Op::FloorDiv | Op::Mod => {
            // For this subset truncation equals floor. Negative inputs,
            // zero divisors and MIN/-1 go through Python's integer path.
            let neg = b.ins().icmp_imm_s(C::SignedLessThan, a, 0);
            let nonpositive = b.ins().icmp_imm_s(C::SignedLessThanOrEqual, r, 0);
            let bad = b.ins().bor(neg, nonpositive);
            guard(b, fail, bad);
            if matches!(op, Op::Mod) {
                b.ins().urem(a, r)
            } else {
                b.ins().udiv(a, r)
            }
        }
        Op::Pow | Op::Div => return None,
        _ => {
            let condition = match op {
                Op::Eq => C::Equal,
                Op::Ne => C::NotEqual,
                Op::Lt => C::SignedLessThan,
                Op::Le => C::SignedLessThanOrEqual,
                Op::Gt => C::SignedGreaterThan,
                Op::Ge => C::SignedGreaterThanOrEqual,
                _ => return None,
            };
            let yes = b.ins().icmp(condition, a, r);
            b.ins().uextend(types::I64, yes)
        }
    })
}

// Cranelift owns executable pages. Reclaim them on all exits, including
// failed compilation. No function pointer is exposed outside this module.
struct Pages(Option<JITModule>);
impl Drop for Pages {
    fn drop(&mut self) {
        if let Some(module) = self.0.take() {
            // SAFETY: this is the unique owner. Native calls borrow the owner
            // synchronously and cannot retain pointers or reenter the VM.
            unsafe { module.free_memory() }
        }
    }
}
pub struct NativeLoop {
    _pages: Pages,
    entry: unsafe extern "C" fn(*mut i64) -> i32,
    slots: Vec<usize>,
}
impl NativeLoop {
    pub fn slots(&self) -> &[usize] {
        &self.slots
    }
    pub fn run(&self, data: &mut [i64; SLOTS]) -> bool {
        // SAFETY: the live module has exactly this C signature. Every load
        // and store uses an aligned, validated constant offset into data.
        // Generated code has no external calls or pointer escape.
        unsafe { (self.entry)(data.as_mut_ptr()) == 1 }
    }
    pub fn compile(code: &[I], start: usize, end: usize) -> Option<Self> {
        let region = validate(code, start, end)?;
        let builder = JITBuilder::with_flags(
            &[("opt_level", "speed"), ("enable_verifier", "true")],
            default_libcall_names(),
        )
        .ok()?;
        let mut pages = Pages(Some(JITModule::new(builder)));
        let module = pages.0.as_mut()?;
        let mut ctx = module.make_context();
        let pointer = module.target_config().pointer_type();
        let mut sig = module.make_signature();
        sig.params.push(AbiParam::new(pointer));
        sig.returns.push(AbiParam::new(types::I32));
        let id = module.declare_anonymous_function(&sig).ok()?;
        ctx.func.signature = sig;
        ctx.func.name = UserFuncName::user(0, id.as_u32());
        let mut fb = FunctionBuilderContext::new();
        let mut b = FunctionBuilder::new(&mut ctx.func, &mut fb);
        let entry = b.create_block();
        let fail = b.create_block();
        let blocks: Vec<_> = (start..=end + 1).map(|_| b.create_block()).collect();
        b.append_block_params_for_function_params(entry);
        b.switch_to_block(entry);
        let ptr = b.block_params(entry)[0];
        let vars: Vec<_> = (0..SLOTS + STACK)
            .map(|_| b.declare_var(types::I64))
            .collect();
        for &slot in &region.slots {
            let val = b
                .ins()
                .load(types::I64, MemFlagsData::new(), ptr, (slot * 8) as i32);
            b.def_var(vars[slot], val);
        }
        b.ins().jump(blocks[0], &[]);
        for (i, d) in region.depths.iter().copied().enumerate() {
            b.switch_to_block(blocks[i]);
            let top = SLOTS + d;
            match code[start + i] {
                I::Small(n) => {
                    let v = b.ins().iconst(types::I64, n);
                    b.def_var(vars[top], v);
                }
                I::Local(slot) => {
                    let v = b.use_var(vars[slot]);
                    b.def_var(vars[top], v);
                }
                I::SetLocal(slot) => {
                    let v = b.use_var(vars[top - 1]);
                    b.def_var(vars[slot], v);
                }
                I::Binary(op) => {
                    let a = b.use_var(vars[top - 2]);
                    let r = b.use_var(vars[top - 1]);
                    let v = arithmetic(&mut b, op, a, r, fail)?;
                    b.def_var(vars[top - 2], v);
                }
                I::JumpFalse(target) => {
                    let test = b.use_var(vars[top - 1]);
                    b.ins()
                        .brif(test, blocks[i + 1], &[], blocks[target - start], &[]);
                    continue;
                }
                I::Jump(target) => {
                    b.ins().jump(blocks[target - start], &[]);
                    continue;
                }
                _ => return None,
            }
            b.ins().jump(blocks[i + 1], &[]);
        }
        b.switch_to_block(*blocks.last()?);
        for &slot in &region.slots {
            let v = b.use_var(vars[slot]);
            b.ins()
                .store(MemFlagsData::new(), v, ptr, (slot * 8) as i32);
        }
        let one = b.ins().iconst(types::I32, 1);
        b.ins().return_(&[one]);
        b.switch_to_block(fail);
        let zero = b.ins().iconst(types::I32, 0);
        b.ins().return_(&[zero]);
        b.seal_all_blocks();
        b.finalize(module.target_config());
        module.define_function(id, &mut ctx).ok()?;
        module.finalize_definitions().ok()?;
        let address = module.get_finalized_function(id);
        // SAFETY: the signature above uses the host C ABI with one pointer
        // and an i32 return. The address stays private and tied to pages.
        let entry = unsafe {
            std::mem::transmute::<*const u8, unsafe extern "C" fn(*mut i64) -> i32>(address)
        };
        Some(Self {
            _pages: pages,
            entry,
            slots: region.slots,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_bad_regions_before_emitting_code() {
        for code in [
            vec![I::Local(SLOTS), I::JumpFalse(3), I::Jump(0)],
            vec![I::Local(0), I::JumpFalse(20), I::Jump(0)],
            vec![I::Local(0), I::JumpFalse(3), I::Small(5), I::Jump(0)],
            vec![I::Binary(Op::Add), I::Jump(0)],
            vec![I::Local(0), I::JumpFalse(1), I::Jump(0)],
        ] {
            assert!(validate(&code, 0, code.len() - 1).is_none());
        }
    }
}
