package main

import (
	"encoding/json"
	"fmt"
	"math"
	"os"
	"regexp"
	"runtime"
	"strings"
)

func fib(n int) int {
	if n < 2 {
		return n
	}
	return fib(n-1) + fib(n-2)
}
func collatz(limit int, fold bool) string {
	best, most := 0, 0
	for start := 1; start < limit; start++ {
		n, steps := start, 0
		for n != 1 {
			if fold {
				odd := n & 1
				if odd != 0 {
					n = 3*n + 1
				}
				n >>= 1
				steps += 1 + odd
			} else {
				if n%2 == 0 {
					n /= 2
				} else {
					n = 3*n + 1
				}
				steps++
			}
		}
		if steps > most {
			most = steps
			best = start
		}
	}
	return fmt.Sprintf("(%d, %d)", best, most)
}
func mandel(n int) int {
	total := 0
	for j := 0; j < n; j++ {
		for i := 0; i < n; i++ {
			cx, cy := 3072*i/n-2048, 2048*j/n-1024
			x, y := 0, 0
			for k := 0; k < 40; k++ {
				if x*x+y*y > 4194304 {
					break
				}
				t := ((x*x - y*y) >> 10) + cx
				y = ((2 * x * y) >> 10) + cy
				x = t
				total++
			}
		}
	}
	return total
}

type Node struct{ left, right *Node }

func tree(n int) *Node {
	if n == 0 {
		return nil
	}
	return &Node{tree(n - 1), tree(n - 1)}
}
func count(p *Node) int {
	if p == nil {
		return 0
	}
	return 1 + count(p.left) + count(p.right)
}
func nbody(n int) int {
	x, y := [3]float64{-1, 0, 1}, [3]float64{0, 1, 0}
	vx, vy := [3]float64{0.1, -0.2, 0.1}, [3]float64{-0.4, 0, 0.4}
	for s := 0; s < n; s++ {
		for i := 0; i < 3; i++ {
			for j := i + 1; j < 3; j++ {
				dx, dy := x[i]-x[j], y[i]-y[j]
				d := dx*dx + dy*dy + 0.01
				f := 0.0001 / (d * math.Sqrt(d))
				vx[i] -= dx * f
				vx[j] += dx * f
				vy[i] -= dy * f
				vy[j] += dy * f
			}
		}
		for i := 0; i < 3; i++ {
			x[i] += vx[i] * 0.0001
			y[i] += vy[i] * 0.0001
		}
	}
	return int(1e6 * (x[0] + y[1] - x[2]))
}
func mul(v []float64, trans bool) []float64 {
	out := make([]float64, len(v))
	for i := range v {
		for j, x := range v {
			k := i + j
			d := i
			if trans {
				d = j
			}
			out[i] += x / float64(k*(k+1)/2+d+1)
		}
	}
	return out
}
func spectral(n int) int {
	u := make([]float64, n)
	var v []float64
	for i := range u {
		u[i] = 1
	}
	for r := 0; r < 10; r++ {
		v = mul(mul(u, false), true)
		u = mul(mul(v, false), true)
	}
	a, b := 0., 0.
	for i := range u {
		a += u[i] * v[i]
		b += v[i] * v[i]
	}
	return int(1e9 * math.Sqrt(a/b))
}
func fannkuch(n int) int {
	p, c := make([]int, n), make([]int, n)
	for i := range p {
		p[i] = i
	}
	r, sign, sum := n, 1, 0
	for {
		for r > 1 {
			c[r-1] = r
			r--
		}
		q := append([]int(nil), p...)
		flips := 0
		for q[0] != 0 {
			end := q[0]
			for i := 0; i < (end+1)/2; i++ {
				q[i], q[end-i] = q[end-i], q[i]
			}
			flips++
		}
		sum += sign * flips
		sign = -sign
		for {
			if r == n {
				return sum
			}
			v := p[0]
			for i := 0; i < r; i++ {
				p[i] = p[i+1]
			}
			p[r] = v
			c[r]--
			if c[r] > 0 {
				break
			}
			r++
		}
	}
}
func run(name string, n int) any {
	switch name {
	case "collatz", "collatz_opt":
		return collatz(n, name == "collatz_opt")
	case "fibonacci":
		return fib(n)
	case "mandelbrot":
		return mandel(n)
	case "binary_trees":
		return count(tree(n))
	case "nbody":
		return nbody(n)
	case "spectral_norm":
		return spectral(n)
	case "fannkuch":
		return fannkuch(n)
	case "hashmap":
		m := make(map[int]int)
		total := 0
		for i := 0; i < n; i++ {
			key := i * 17 % 4093
			m[key]++
			total += m[key]
		}
		return total
	case "strings":
		s := strings.ReplaceAll(strings.Repeat("alpha-Beta-42;", n), "alpha", "A")
		total := 0
		for _, c := range s {
			total += int(c)
		}
		return total
	case "regex":
		return len(regexp.MustCompile("[a-z][a-z][0-9]+").FindAllStringIndex(strings.Repeat("ab12 cd3 xy987 Zz77 ", n), -1))
	case "json_parse":
		var values []int
		err := json.Unmarshal([]byte("["+strings.Repeat("123,45,6,", n)+"0]"), &values)
		if err != nil {
			panic(err)
		}
		total := 0
		for _, v := range values {
			total += v
		}
		return total
	}
	panic(name)
}
func main() {
	fmt.Println("READY")
	var n int
	for {
		if _, err := fmt.Scan(&n); err != nil {
			break
		}
		fmt.Println(run(os.Args[1], n))
	}
	var stats runtime.MemStats
	runtime.ReadMemStats(&stats)
	fmt.Fprintln(os.Stderr, "go_mallocs", stats.Mallocs)
}
