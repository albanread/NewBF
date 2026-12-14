// expect: 76
// N47: 'case let .A(x, y)': the let is for each name.
using System;
enum Ev { case Enter(int64 a, int32 s); case Leave(int64 t); case Two(int a, int b); case End; }
class Program { static Ev[4] sE = .(.Enter(5, 2), .Leave(30), .Two(4, 100), .End);
 public static int32 Main() { int r = 0; for (let e in sE) { switch (e) { case let .Enter(a, s): r += a * s; case var .Leave(t): t += 1; r += t; case let .Two(x, 7): r += 1000; case let .Two(x, _): r += x; case .End: r += 1; } }
 if (sE[1] case let .Leave(q)) r += q; return (int32)r; } } // 10+31+4+1+30=76
