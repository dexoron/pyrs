import com.google.gson.Gson;
import java.io.*;
import java.lang.management.ManagementFactory;
import java.util.*;
import java.util.regex.*;

public class Bench {
  static int fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
  static String collatz(int limit, boolean folded) {
    int best = 0, most = 0;
    for (int start = 1; start < limit; start++) {
      long n = start;
      int steps = 0;
      while (n != 1) {
        if (folded) {
          int odd = (int)(n & 1);
          n = (odd == 1 ? 3 * n + 1 : n) >> 1;
          steps += 1 + odd;
        } else {
          if (n % 2 == 0)
            n = n / 2;
          else
            n = 3 * n + 1;
          steps++;
        }
      }
      if (steps > most) {
        best = start;
        most = steps;
      }
    }
    return "(" + best + ", " + most + ")";
  }
  static int mandel(int n) {
    int total = 0;
    for (int j = 0; j < n; j++)
      for (int i = 0; i < n; i++) {
        int cy = 2048 * j / n - 1024, cx = 3072 * i / n - 2048, x = 0, y = 0;
        for (int k = 0; k < 40; k++) {
          if (x * x + y * y > 4194304)
            break;
          int t = ((x * x - y * y) >> 10) + cx;
          y = ((2 * x * y) >> 10) + cy;
          x = t;
          total++;
        }
      }
    return total;
  }
  record Node(Node l, Node r) {}
  static Node tree(int n) {
    return n == 0 ? null : new Node(tree(n - 1), tree(n - 1));
  }
  static int count(Node t) {
    return t == null ? 0 : 1 + count(t.l) + count(t.r);
  }
  static int nbody(int n) {
    double x[] = {-1, 0, 1}, y[] = {0, 1, 0}, vx[] = {0.1, -0.2, 0.1},
           vy[] = {-0.4, 0, 0.4};
    for (int s = 0; s < n; s++) {
      for (int i = 0; i < 3; i++)
        for (int j = i + 1; j < 3; j++) {
          double dx = x[i] - x[j], dy = y[i] - y[j],
                 d = dx * dx + dy * dy + 0.01, f = 0.0001 / (d * Math.sqrt(d));
          vx[i] -= dx * f;
          vx[j] += dx * f;
          vy[i] -= dy * f;
          vy[j] += dy * f;
        }
      for (int i = 0; i < 3; i++) {
        x[i] += vx[i] * 0.0001;
        y[i] += vy[i] * 0.0001;
      }
    }
    return (int)(1000000 * (x[0] + y[1] - x[2]));
  }
  static double[] mul(double[] v, boolean t) {
    int n = v.length;
    double[] out = new double[n];
    for (int i = 0; i < n; i++)
      for (int j = 0; j < n; j++) {
        int k = i + j;
        out[i] += v[j] / (k * (k + 1) / 2 + (t ? j : i) + 1);
      }
    return out;
  }
  static int spectral(int n) {
    double[] u = new double[n], v = null;
    Arrays.fill(u, 1.0);
    for (int r = 0; r < 10; r++) {
      v = mul(mul(u, false), true);
      u = mul(mul(v, false), true);
    }
    double a = 0, b = 0;
    for (int i = 0; i < n; i++) {
      a += u[i] * v[i];
      b += v[i] * v[i];
    }
    return (int)(1e9 * Math.sqrt(a / b));
  }
  static int fannkuch(int n) {
    int[] p = new int[n], c = new int[n];
    int r = n, sign = 1, sum = 0;
    for (int i = 0; i < n; i++)
      p[i] = i;
    for (;;) {
      while (r > 1) {
        c[r - 1] = r;
        r--;
      }
      int[] q = p.clone();
      int flips = 0;
      while (q[0] != 0) {
        int end = q[0];
        for (int i = 0; i < (end + 1) / 2; i++) {
          int t = q[i];
          q[i] = q[end - i];
          q[end - i] = t;
        }
        flips++;
      }
      sum += sign * flips;
      sign = -sign;
      for (;;) {
        if (r == n)
          return sum;
        int v = p[0];
        for (int i = 0; i < r; i++)
          p[i] = p[i + 1];
        p[r] = v;
        if (--c[r] > 0)
          break;
        r++;
      }
    }
  }
  static Object run(String name, int n) {
    int sum = 0;
    switch (name) {
    case "collatz":
    case "collatz_opt":
      return collatz(n, name.equals("collatz_opt"));
    case "fibonacci":
      return fib(n);
    case "mandelbrot":
      return mandel(n);
    case "nbody":
      return nbody(n);
    case "binary_trees":
      return count(tree(n));
    case "fannkuch":
      return fannkuch(n);
    case "spectral_norm":
      return spectral(n);
    case "hashmap":
      var map = new HashMap<Integer, Integer>();
      for (int i = 0; i < n; i++) {
        int key = i * 17 % 4093, v = map.getOrDefault(key, 0) + 1;
        map.put(key, v);
        sum += v;
      }
      return sum;
    case "strings":
      String text = "alpha-Beta-42;".repeat(n).replace("alpha", "A");
      for (int i = 0; i < text.length(); i++)
        sum += text.charAt(i);
      return sum;
    case "regex":
      var m = Pattern.compile("[a-z][a-z][0-9]+")
                  .matcher("ab12 cd3 xy987 Zz77 ".repeat(n));
      while (m.find())
        sum++;
      return sum;
    case "json_parse":
      int[] values = new Gson().fromJson("["
                                             + "123,45,6,".repeat(n) + "0]",
                                         int[].class);
      for (int x : values)
        sum += x;
      return sum;
    default:
      throw new IllegalArgumentException(name);
    }
  }
  public static void main(String[] args) throws Exception {
    BufferedReader input = new BufferedReader(new InputStreamReader(System.in));
    System.out.println("READY");
    String line;
    while ((line = input.readLine()) != null)
      System.out.println(run(args[0], Integer.parseInt(line)));
    var jit = ManagementFactory.getCompilationMXBean();
    if (jit != null && jit.isCompilationTimeMonitoringSupported())
      System.err.println("jit_ms " + jit.getTotalCompilationTime());
  }
}
