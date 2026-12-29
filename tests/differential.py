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
def run(binary, args):
    p = subprocess.run([binary, *args], capture_output=True, timeout=5)
    error = p.stderr.decode().strip().splitlines()
    return p.returncode, p.stdout, error[-1].split(':')[0] if error else ''

failures = 0
for args in [["examples/fib.py"], *[["-c", src] for src in cases]]:
    expected = run(sys.executable, args)
    actual = run(sys.argv[1], args)
    if actual != expected:
        print(args, expected, actual)
        failures += 1
print(f"{len(cases)+1} cases, {failures} failures")
sys.exit(bool(failures))
