# SPDX-License-Identifier: GPL-3.0-or-later
"""Fixed semantic probes. Keep unsupported programs in the denominator."""
import json
import subprocess
import sys

from oracle import engines, run, target


PROBES = {
    "integer": "print(2**100, -7//3, 7%-3)",
    "float": "print(3/2, -7.5//2, 7.5%-2)",
    "mixed_numbers": "print(2**53+1 == float(2**53))",
    "unicode": "print('🐍абв'[::-1])",
    "list_alias": "a=[1,2]; b=a; b.append(3); print(a)",
    "list_slice": "a=[1,2,3]; a[::-1]=a; print(a)",
    "dict_order": "d={True:'a',2:'b',1.0:'c'}; print(d,list(d))",
    "dict_items": "for k,v in {'a':1,'b':2}.items(): print(k,v)",
    "set": "s={1,True,2}; s.add(3); print(len(s),3 in s)",
    "tuple_iter": "for item in (1,2,3): print(item)",
    "nested_list": "a=[[1],[2]]; a[0].append(3); print(a)",
    "nested_dict": "d={'x':[1]}; print(d['x'][0])",
    "cycle": "a=[]; a.append(a); print(a)",
    "unpacking": "x,y=(1,2); print(y,x)",
    "loop": "for x in range(5):\n if x==1: continue\n if x==3: break\n print(x)",
    "function": "def f(x): return x+1\nprint(f(2))",
    "default_arg": "def f(x=2): return x\nprint(f())",
    "closure": "def f(x): return lambda y:x+y\nprint(f(3)(4))",
    "exception": "try: 1/0\nexcept ZeroDivisionError: print('caught')",
    "raise": "raise ValueError('bad')",
    "finally": "try: print(1)\nfinally: print(2)",
    "math": "import math\nprint(math.sqrt(4))",
    "import": "from math import sqrt\nprint(sqrt(4))",
    "stdlib": "import statistics\nprint(statistics.mean([1,2,3]))",
    "class": "class A: pass\na=A(); a.x=1; print(a.x)",
    "descriptor": "class A:\n @property\n def x(self): return 3\nprint(A().x)",
    "comprehension": "print([i*i for i in range(4)])",
    "generator": "def f(): yield 1\nprint(list(f()))",
    "iterator": "it=iter([1,2]); print(next(it),next(it))",
    "async": "async def f(): return 42\nprint(f.__name__)",
}


def main():
    results = {engine: {} for engine in engines}
    for name, source in PROBES.items():
        expected = run(sys.executable, ["-c", source])
        if expected[0] and name != "raise":
            raise RuntimeError(f"invalid reference for {name}: {expected}")
        for engine in engines:
            try:
                actual = run(sys.argv[1], [f"--engine={engine}", "-c", source])
                results[engine][name] = actual == expected
            except subprocess.TimeoutExpired:
                results[engine][name] = False
    report = {"suite": "semantics-v1", "cpython": target, "total": len(PROBES), "engines": {}}
    for engine, cases in results.items():
        count = sum(cases.values())
        report["engines"][engine] = {
            "passed": count,
            "percent": round(100 * count / len(PROBES), 2),
            "failed": [name for name, ok in cases.items() if not ok],
        }
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
