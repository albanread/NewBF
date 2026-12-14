// expect: 132
// N47: 'case .Ok(out v)' in one arm and a case within a case in another.
using System;
enum PE { case InvalidChar(int partial); case NoV; case Err2; }
class Program { static Result<int, PE> F(int n) { if (n == 0) return .Ok(5); if (n == 1) return .Err(.InvalidChar(6)); return .Err(.NoV); }
 static int G(int n) { int v; switch (F(n)) { case .Ok(out v): case .Err(.InvalidChar(out v)): v += 100; case .Err: v = 1; } return v; }
 static int H(int n) { switch (F(n)) { case .Ok(int len): return len; case .Err(.InvalidChar(let i)): return i * 2; case .Err(let e): return 3; } }
 public static int32 Main() => (int32)(G(0) + G(1) + G(2) + H(0) + H(1) + H(2)); } // 5+106+1+5+12+3=132
