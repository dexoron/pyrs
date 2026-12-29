#pragma once
#include <json-c/json.h>
#include <math.h>
#include <regex.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef __cplusplus
#include <unordered_map>
#else
#include <glib.h>
#endif

static long long fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
static void collatz(int limit, int folded) {
  int best = 0, most = 0;
  for (int start = 1; start < limit; start++) {
    uint64_t n = start;
    int steps = 0;
    while (n != 1) {
      if (folded) {
        int odd = n & 1;
        n = (odd ? 3 * n + 1 : n) >> 1;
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
  printf("(%d, %d)\n", best, most);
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
typedef struct Tree {
  struct Tree *l, *r;
} Tree;
static Tree *tree(int n) {
  if (!n)
    return NULL;
#ifdef __cplusplus
  Tree *p = new Tree;
#else
  Tree *p = malloc(sizeof(Tree));
#endif
  p->l = tree(n - 1);
  p->r = tree(n - 1);
  return p;
}
static int count_tree(Tree *p) {
  if (!p)
    return 0;
  int size = 1 + count_tree(p->l) + count_tree(p->r);
#ifdef __cplusplus
  delete p;
#else
  free(p);
#endif
  return size;
}
static int nbody(int n) {
  double x[] = {-1, 0, 1}, y[] = {0, 1, 0}, vx[] = {0.1, -0.2, 0.1},
         vy[] = {-0.4, 0, 0.4};
  for (int s = 0; s < n; s++) {
    for (int i = 0; i < 3; i++)
      for (int j = i + 1; j < 3; j++) {
        double dx = x[i] - x[j], dy = y[i] - y[j], d = dx * dx + dy * dy + 0.01,
               f = 0.0001 / (d * sqrt(d));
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
static char *repeat_text(const char *s, int n) {
  size_t len = strlen(s);
  char *text = (char *)malloc(n * len + 4);
  for (int i = 0; i < n; i++)
    memcpy(text + i * len, s, len);
  text[n * len] = 0;
  return text;
}
static int parse_json(int n) {
  char *text = repeat_text("123,45,6,", n);
  size_t len = strlen(text);
  memmove(text + 1, text, len);
  text[0] = '[';
  strcpy(text + 1 + len, "0]");
  json_object *a = json_tokener_parse(text);
  int sum = 0;
  for (size_t i = 0; i < json_object_array_length(a); i++)
    sum += json_object_get_int(json_object_array_get_idx(a, i));
  json_object_put(a);
  free(text);
  return sum;
}
static int matches(int n) {
  char *text = repeat_text("ab12 cd3 xy987 Zz77 ", n);
  regex_t re;
  regmatch_t m;
  int count = 0;
  if (regcomp(&re, "[a-z][a-z][0-9]+", REG_EXTENDED))
    exit(2);
  size_t len = strlen(text);
  for (char *p = text; p < text + len;) {
    m.rm_so = 0;
    m.rm_eo = (regoff_t)(text + len - p);
    if (regexec(&re, p, 1, &m, REG_STARTEND))
      break;
    count++;
    p += m.rm_eo;
  }
  regfree(&re);
  free(text);
  return count;
}
static int strings(int n) {
  char *text = repeat_text("alpha-Beta-42;", n), *dest = text;
  for (char *p = text; *p;) {
    if (!strncmp(p, "alpha", 5)) {
      *dest++ = 'A';
      p += 5;
    } else
      *dest++ = *p++;
  }
  int sum = 0;
  for (char *p = text; p < dest; p++)
    sum += *p;
  free(text);
  return sum;
}
static int hashmap(int n) {
  int total = 0;
#ifdef __cplusplus
  std::unordered_map<int, int> map;
  for (int i = 0; i < n; i++)
    total += ++map[i * 17 % 4093];
#else
  GHashTable *map = g_hash_table_new(g_direct_hash, g_direct_equal);
  for (int i = 0; i < n; i++) {
    gpointer key = GINT_TO_POINTER(i * 17 % 4093);
    int v = GPOINTER_TO_INT(g_hash_table_lookup(map, key)) + 1;
    g_hash_table_insert(map, key, GINT_TO_POINTER(v));
    total += v;
  }
  g_hash_table_destroy(map);
#endif
  return total;
}
static void multiply(int n, double *v, double *out, int transposed) {
  for (int i = 0; i < n; i++) {
    double s = 0;
    for (int j = 0; j < n; j++) {
      int k = i + j;
      s += v[j] / (k * (k + 1) / 2 + (transposed ? j : i) + 1);
    }
    out[i] = s;
  }
}
static int spectral(int n) {
  double *u = (double *)malloc(n * sizeof(double)),
         *v = (double *)malloc(n * sizeof(double)),
         *t = (double *)malloc(n * sizeof(double));
  for (int i = 0; i < n; i++)
    u[i] = 1;
  for (int r = 0; r < 10; r++) {
    multiply(n, u, t, 0);
    multiply(n, t, v, 1);
    multiply(n, v, t, 0);
    multiply(n, t, u, 1);
  }
  double a = 0, b = 0;
  for (int i = 0; i < n; i++) {
    a += u[i] * v[i];
    b += v[i] * v[i];
  }
  free(t);
  free(v);
  free(u);
  return (int)(1e9 * sqrt(a / b));
}
static int fannkuch(int n) {
  int p[12], q[12], count[12], r = n, sign = 1, sum = 0;
  if (n < 1 || n > 12)
    exit(2);
  for (int i = 0; i < n; i++)
    p[i] = i;
  for (;;) {
    while (r > 1) {
      count[r - 1] = r;
      r--;
    }
    memcpy(q, p, n * sizeof(int));
    int flips = 0;
    while (q[0]) {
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
      if (--count[r] > 0)
        break;
      r++;
    }
  }
}
static int worker(int argc, char **argv) {
  if (argc != 2)
    return 2;
  const char *name = argv[1];
  int n;
  puts("READY");
  fflush(stdout);
  while (scanf("%d", &n) == 1) {
    if (n < 1 || n > 1000000)
      return 2;
    if (!strcmp(name, "collatz") || !strcmp(name, "collatz_opt"))
      collatz(n, !strcmp(name, "collatz_opt"));
    else {
      long long result;
      if (!strcmp(name, "fibonacci"))
        result = fib(n);
      else if (!strcmp(name, "mandelbrot"))
        result = mandel(n);
      else if (!strcmp(name, "nbody"))
        result = nbody(n);
      else if (!strcmp(name, "binary_trees"))
        result = count_tree(tree(n));
      else if (!strcmp(name, "hashmap"))
        result = hashmap(n);
      else if (!strcmp(name, "strings"))
        result = strings(n);
      else if (!strcmp(name, "regex"))
        result = matches(n);
      else if (!strcmp(name, "json_parse"))
        result = parse_json(n);
      else if (!strcmp(name, "spectral_norm"))
        result = spectral(n);
      else if (!strcmp(name, "fannkuch"))
        result = fannkuch(n);
      else
        return 2;
      printf("%lld\n", result);
    }
    fflush(stdout);
  }
  return 0;
}
