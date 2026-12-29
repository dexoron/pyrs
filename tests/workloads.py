# SPDX-License-Identifier: GPL-3.0-or-later
workloads = {
    "fib": ("def fib(n):\n if n < 2: return n\n return fib(n-1)+fib(n-2)\nprint(fib(24))", b"46368\n"),
    "sum": ("s=0\nfor i in range(200000): s=s+i\nprint(s)", b"19999900000\n"),
    "parse": ("x=1+2*3\n" * 10000 + "print(x)", b"7\n"),
}
