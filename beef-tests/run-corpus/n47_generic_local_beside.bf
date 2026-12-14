// expect: 114
// N47: a generic local function beside one that is not, 'Read(out q.a)'.
using System;
class St { public int32 a; public int64 b; }
class Program { static int sN;
 static int G(St q) { int n = 0; void Read<T>(out T v) where T : struct { v = default; n += sizeof(T); } void Read(String s) { n += 100; } Read(out q.a); Read(out q.b); int16 z; Read(out z); Read("x"); return n; }
 public static int32 Main() => (int32)G(scope St()); } // 4+8+2+100=114
