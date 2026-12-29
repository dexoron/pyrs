# SPDX-License-Identifier: GPL-3.0-or-later
"""Run from the workspace root with a built pyrs executable."""
import subprocess
import sys
import tomllib
from pathlib import Path

target = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"].split("-")[0]
if sys.implementation.name != "cpython" or sys.version.split()[0] != target:
    sys.exit(f"Requires CPython {target}")
cases = [
    "a=[1,2,3]; b=a; b.append(4); print(a,a is b,a[-1]); c=b[:]; c[0]=0; print(a,c)",
    "a=[1,2]; a[0],a[1]=a[1],a[0]; a[0]+=2; print(a)",
    "a=b=[1.0]*3; a[-1]=2.5; print(b,len(a),int(-2.7),3/2)",
    "print(2.0**3, -0.0, 1e-8, 1e20, 1.0/2)",
    "print(1/0.0)", "print([1][-2])", "a=[1]; a[2]=0",
    "print(2 and 3, 0 or 4, not [], 1<2<3, 4<3<missing, 1 or missing)",
    "print(3<<4, ~2, 1|2, 3^7, 1 in [1,2], 'b' not in 'abc')",
    "a={'k':1, 'v':2}; print(a['k'], 'v' in a, len(a))",
    "import math as m\nprint(m.sqrt(9),m.sqrt(2.25))",
    "import math\nprint(math.sqrt(-1))",
    "import json\nprint(json.loads('[1, 2, null, true, 1.5, 123456789012345678901]'))",
    "import re\nfor m in re.finditer('[a-z]+','ab 12 cd'): print(m.group())",
    "for i in range(4):\n if i==1: continue\n if i==2: break\n print(i)\nelse: print(7)\nfor i in range(0): pass\nelse: print(9)",
    "def f(n):\n s=0\n for i in range(n): s+=i*i\n return s\nprint(f(1000))",
    "def f(n):\n s=0\n while n:\n  s=(s*s+n*n)%1000\n  n-=1\n return s\nprint(f(18))",
    "def idx(): print(1);return 0\na=[1];a[idx()]+=3;print(a)",
    "def f(n):\n s=0\n for i in range(n):\n  if i%2: s+=1\n  else: s-=1\n return s,i\nprint(f(201))",

    "d={}; b=d; b[True]=1; d['x']=2; print(d[1],len(b),b.get(4),d.get(None,3))",
    "d={}; d[2**90]='v'; print(d[2**90]); print(d[3])",
    "print((4,5)[-2], (1,2)[True]); print((1,)[-3])",
    "print((1,)[2**100])", "print((1,)['a'])",
    "def f(x: int) -> int: return x+1\nprint(f(41))",
    "for ch in 'aб🍇'.replace('б', '蛇'): print(ord(ch))",
    "print(ord('xx'))",

    "print(-7//3, 7//-3, -7%3, 7%-3, -8%-4, -5>>1, -3 & 7)",
    "print(2**100//-7, 2**100%-7, -2**100>>150, 2**100 & 7)",
    "print(9223372036854775807+1, 9223372036854775807*3, (-2**63)//-1)",
    "print(1//0)", "print(7%0)", "print(1>>-1)",
    "print((1,), (), (True, None, (2, 3)), len((1,2)))",
    "print(1 if 2 else missing, missing if 0 else 4)",
    "def f(n): n+=1; return n, n//-3, n%-3\nprint(f(9223372036854775807))",
    "def f(n): return (n+1)*3, (n%2)==0, n>>1\nprint(f(-3), f(2**100))",
    "def f(x): return x//0\nf(3)",
    "def f(n):\n if n: x=1\n return x\nf(0)",

    "", "# comment", "print()", "print(2**100, 0xFF, 1_000)",
    "print('Привет, мир!', 'Python'*3, len('🐍ю'))",
    "a = 3; print(-a**2, 2**3**2, (2+3)*4)",
    "print(True, False, None, 4 != 3, 5 >= 6)",
    "for i in range(5, -1, -2):\n print(i)",
    "n=4\nwhile n:\n n=n-1\n if n==2: print('two')\n elif n: print(n)\n else: print(None)",
    "def calculate(a,b): return a*b+10\nprint(calculate(5,6))",
    "x=4\ndef f(x): x=x+1; return x\nprint(f(1),x)",
    "def f(): pass\nprint(f())",
    "x=2\ndef f(): print(x); x=1\nf()",
    "def f(): return 10/0\nprint('start'); f()",
    "print(unknown)", "return 1", "x =", "range(0, 5, 0)",
    "def f(x): return x\nf()", "def f(): return f()\nf()",
    "for x in range(3):\n for y in range(x): print(x,y)",
]
# Cross the backedge threshold and exercise both successful and failing guards.
for expr in ("x + (n - 1)", "(x + n) * 2", "x * 3 + n >> 1", "x // -3",
             "x % -7", "x >> 3", "x & n", "n if x else 1", "x * 2 + 1 if n & 1 else x >> 1"):
    cases.append(f"def f(x,n):\n while n:\n  x={expr}\n  n=n-1\n return x\nprint(f(2,70),f(2**90,32))")
cases.extend([
    "def f(n):\n while n:\n  n=n-1\n  x=1//n\nf(45)",
    "def f(n):\n x=2\n while n:\n  if n==3: x='a'\n  x=x*2\n  n=n-1\n return x\nprint(f(40))",
    "def f(n):\n while n:\n  n=n-1\n  if n==1: return x\n  if n<0: x=1\nf(50)",
    "def f(a,b): return a-b\ndef g(): return 42\nprint(f(5,2),g(),f(g(),f(3,1)))",
    "def f(n):\n while n:\n  n=n-1\n return n\ndef g(x): return x+1\nprint(f(40),g(2),f(30))",
    "def f(x):\n if x: a=123\n return a\nprint(f(1)); f(0)",
])

def run(binary, args):
    p = subprocess.run([binary, *args], capture_output=True, timeout=5)
    error = p.stderr.decode().strip().splitlines()
    return p.returncode, p.stdout, error[-1].split(':')[0] if error else ''

engines = ["vm", "adaptive"]
if "--engine=cranelift" in subprocess.check_output([sys.argv[1], "--help"], text=True):
    engines.append("cranelift")
failures = 0
for args in [["examples/fib.py"], *[["-c", src] for src in cases]]:
    expected = run(sys.executable, args)
    for engine in engines:
        actual = run(sys.argv[1], [f"--engine={engine}", *args])
        if actual != expected:
            print(engine, args, expected, actual)
            failures += 1
print(f"{len(cases)+1} cases x {len(engines)} engines, {failures} failures")
sys.exit(bool(failures))
