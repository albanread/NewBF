// expect: 42
// N45: `.Make(1)` among the arguments of a `params S[]` beside a `params Object[]`.
using System; 
struct S { public int a; public this(int x) { a = x; } public static S Mk<T>(T x) { S s = .(5); return s; } }
class Program { static int F(S f, params S[] o) { int n = f.a; for (let s in o) n += s.a; return n; }
 static int G(S f, params S[] o) { int n = f.a; for (let s in o) n += s.a; return n; }
 static int G(Object f, params Object[] o) { return -1; }
static int Main() { S z = .(9); 
if (F(.Mk(1), .Mk(2), .(3), z) != 22) return 1;
if (G(.Mk(1), .Mk(2), .(3), z) != 22) return 2;
return G(null, 2) == -1 ? 42 : 3; } }
