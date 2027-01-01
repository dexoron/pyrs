# SPDX-License-Identifier: GPL-3.0-or-later
"""Run from the workspace root with a built pyrs executable."""
import sys

from oracle import engines, run

cases = [
    "a=[]; d={'a':a}; t=(a,); a.append(t); a.append(d); print(t,a,d); print(list(d.items()))",
    "a=[1]; b=[a,a]; c=b[:]; c[1].append(2); print(b,c,b is c,c[0] is b[1])",
    "a=[{}]*3; a[-1]['x']=[1]; a[1]['x'].append(2); print(a,a[0] is a[2])",
    "a=[1,2]; a[:]=[a]; print(a); a[0]=[1]; print(a)",
    "d={}; d['self']=d; print(d,d['self'] is d); print(list(d.values()))",
    "print([[1],{'x':2}] == [[True],{'x':2.0}], {1,2}=={2,True}, [1] != (1,), [1] in [[1],[2]])",
    "a=[]; b=[]; a.append(a); b.append(b); print(a==a); print(a==b)",
    "a={'y':2,'x':[[1],2]}; print(a=={'x':[[True],2.0],'y':2},a!={'x':[[1],2]})",
    "from json import loads\nprint(loads('{\"z\": [1, {\"b\":true}], \"a\":null, \"z\": [2,3]}'))",
    "from json import loads\na=loads('[{\"x\": [1, 2]}, {\"y\": 1.5}]'); a[0]['x'].append(3); print(a)",
    "def f(a,b=2,c=3,*rest): return a,b,c,rest\nprint(f(1),f(c=4,a=1),f(1,2,3,4,5))",
    "def f(a, b=1): print(a,b)\nf(1,a=3)",
    "def f(a): return a\nf(b=3)",
    "def f(a,b): return a+b\nf(b=2)",
    "def f(*args): return args\nprint(f(),f(1,2),f([1],2))",
    "def init(n): print(n); return n\ndef f(x=init(1),y=init(2)): print(x,y)\nf();f(y=4);f(7)",
    "def f(a=[]): a.append(len(a)); return a\nprint(f(),f(),f([9]),f())",
    "def f(a=[]): a.append(1);return a\nfor i in range(500): x=[];x.append(x)\nprint(f(),f())",
    "def f(x):\n for i in range(500): a=[i];a.append(a)\n return x\nprint(f([{'a':[1]}]))",
    "def consume():\n for i in range(500): x=[];x.append(x)\n return 3\nprint([1],consume(),[2])",
    "it=iter([[1],[2]]); print(next(it));\nfor i in range(500): a=[];a.append(a)\nprint(next(it))",
    "from math import sqrt as root\nfrom json import loads\nprint(root(9), loads('[2, 4]'))",
    "from re import finditer as find\nfor m in find('[a-z]+','ab 12 cd'): print(m.group())",
    "try: from math import missing\nexcept ImportError: print('missing')",
    "def f():\n from math import sqrt\n return sqrt(9)\nprint(f())",
    "a=[1,2]; it=iter(a); b=it; print(next(it),next(b),next(it,42),iter(it) is it); a.append(3); print(next(it,0))",
    "it=iter(range(6,0,-2)); print(next(it)); print(list(it)); next(it)",
    "it=iter('ю🐍x'); print(next(it));\nfor x in it: print(x)\nprint(next(it,None))",
    "it=iter({'a':1,'b':2}.items()); print(next(it)); print(next(it))",
    "try: next(iter([]))\nexcept StopIteration: print('end')",
    "print(2**53+1==float(2**53),2**53+1>float(2**53),-2**90<-1.5, 0>-0.5,1<1.5,1.5>1)",
    "print(2**1000 < float('inf'),float('nan') != 0, 0 <= float('nan'), 1.0==True)",
    "def fail(x): return 1//x\ndef run(): return fail(0)\ntry: print(7,run())\nexcept ValueError: print(1)\nexcept ArithmeticError: print(2)\nelse: print(3)\nprint(4)",
    "try: print(1)\nexcept: print(2)\nelse: print(3)",
    "try:\n try: raise ValueError('bad')\n except KeyError: print(1)\nexcept Exception: print(2)",
    "def f():\n try: return {}[1]\n except LookupError: return 'missing'\nprint(f(),f())",
    "for i in range(5):\n try:\n  if i==1: continue\n  if i==3: break\n  print(1//i)\n except ZeroDivisionError: print('zero')\nelse: print('done')",
    "try:\n for x in range(2):\n  for y in range(2): raise ValueError\nexcept ValueError: print('caught')",
    "try: 1/0\nexcept ZeroDivisionError: raise TypeError('bad')",
    "try: print(1)\nexcept: print(2)\nelse: raise ValueError('bad')",
    "raise ValueError('bad')", "raise 1",
    "d={True:'first', 's':2, 1.0:'last', -0.0:3, 0:4, None:5}; print(d,list(d),d is d)",
    "d={2**100:1, 0.5:2, 1e100:3}; print(d[float(2**100)],d[0.5],d[int(1e100)])",
    "d=dict(); v=d.values(); d['a']=2; d['b']=3; print(list(v),list(d.keys()));\nfor k,x in d.items(): d[k]=x+1; print(k,x)\nprint(d)",
    "d={1:2}\nfor k in d: d[2]=3",
    "print({[]:0})",
    "s={1,True,1.0,2.5}; t=s; t.add(3); print(len(s),3 in s,s is t, s==None)",
    "s=set('абб'); print(len(s), 'а' in s, 'в' not in s, set());\nfor x in s: s.add('z')",
    "print({[]})",
    "for x in (1, 'a', (2,3)): print(x)\nprint(2 in (3,2))",
    "a=list(range(6)); print(a[::-1],a[4:0:-2],a[:-1:-1],a[2**90::-2**100],a[-2**90:2**90:3])",
    "print('🐍абв'[::2], '🐍абв'[::-1], (1,2,3,4)[1:-1], ()[::-1])",
    "a=[1,2,3]; b=a; a[1:2]=a; a[3:2]=[0]; a[::-1]=a; print(b); a[::2]=range(3); print(a)",
    "a=[1,2,3]; a[::2]=[0]",
    "print('a'[::0])", "print([1,2][1.5:])",
    "print(-7.5//2, 7.5%-2, -8.0%4, 8.0%-4, 1.0//0.1, 0.0//-2.0)",
    "print(2.0%0)",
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
if __name__ == "__main__":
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
