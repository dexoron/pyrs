# 0002. Guarded loop blocks and reusable frames

Accepted for the experimental integer subset.

The default adaptive engine uses the same immutable bytecode and arithmetic as
the baseline VM. After 16 backward jumps in one function frame, functions with
locals and at most 4096 instructions get a side table indexed by original PC.
This threshold counts all loops in the frame. Short-lived frames do not train
each other. The table covers assignments and conditional branches with up to
three scalar operations in selected stack orders. Forward joins are bounded.
No lookahead crosses a call or evaluates both arms of a conditional.

A block reads only local small integers and literals. It commits one store or
branch after all guards succeed. Unsupported types, overflow, unbound slots,
invalid shifts and division by zero return to the original PC with the operand
stack intact. The ordinary VM then computes the result or reports the error.
The explicit vm mode bypasses this table. Both modes reuse empty frame buffers
within a single execution, up to 64 frames and 1024 combined slots per frame.
No function values, loop iterators or adaptive state survive reuse.

The table is local to the interpreter. It emits no machine code. A future
Cranelift experiment should first define a stable exit contract with the resume
PC, live values, exception state and object ownership. Keep native code optional
and test it against both current paths. Mutable object semantics and exception
handling remain prerequisites for a general JIT.
