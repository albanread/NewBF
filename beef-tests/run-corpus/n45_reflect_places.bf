// expect: 42
// N45: a method is called, and a field read and set, through `Variant`s and
// through pointers: a pointer or a reference gives its own place to a `ref`
// parameter, and a copy its copy.
using System; using System.Reflection;
[Reflect] struct S { public int mA; public int mB; public int Get(int a) { return a + mA * 100; } public int Put(int a) mut { mB += a; return mB; } }
[Reflect] class C { public int32 mA = 123; public String mS = "A"; public static int32 sA = 5; 
 public static float F(int32 a, float c, ref int32 d, ref S s) { d += a; s.mA += a; return a + c; }
 public static S G(ref int32 a, ref String b) { a += 1000; b = "B"; S s; s.mA = 12; s.mB = 3; return s; } 
 public virtual int V(int32 a) { return a + mA; } }
class Program { static int sN; static int sBad; static void Is(bool b) { sN++; if (!b) { Console.WriteLine("bad {}", sN); sBad++; } }
static int Main() {
 Type t = typeof(C); C c = scope .(); int32 d = 0; S s = .() { mA = 1, mB = 2 };
 var f = t.GetMethod("F").Value;
 var r = f.Invoke(null, (int32)100, 3.0f, &d, &s).Get(); Is(d == 100 && s.mA == 101); Is(r.Get<float>() == 103);
 r = f.Invoke(.(), .Create((int32)100), .Create(3.0f), .Create(&d), .Create(&s)).Get(); Is(d == 200 && s.mA == 201); Is(r.Get<float>() == 103);
 Object od = d; Object os = s; f.Invoke(null, (int32)100, 3.0f, od, os).IgnoreError(); Is((int32)od == 300 && ((S)os).mA == 301 && d == 200);
 Variant dv = .CreateOwned(d), sv = .CreateOwned(s); f.Invoke(.(), .Create((int32)100), .Create(3.0f), dv, sv).IgnoreError(); Is(dv.Get<int32>() == 300 && d == 200 && sv.Get<S>().mA == 301); dv.Dispose(); sv.Dispose();
 var fa = t.GetField("mA").Value; var fs = t.GetField("mS").Value;
 var va = fa.GetValueReference(c).Value; var vs = fs.GetValueReference(c).Value;
 Is(va.Get<int32>() == 123 && vs.Get<String>() == "A");
 r = t.GetMethod("G").Value.Invoke(.(), va, vs).Value; Is(c.mA == 1123 && c.mS == "B" && r.Get<S>().mA == 12); Is(va.Get<int32>() == 1123);
 r = t.GetMethod("V").Value.Invoke(.Create(c), .Create((int32)1)).Value; Is(r.Get<int>() == 1124);
 var fsa = t.GetField("sA").Value; var v2 = fsa.GetValueReference(null).Value; Is(v2.Get<int32>() == 5);
 Type ts = typeof(S); var g = ts.GetMethod("Get").Value; var p = ts.GetMethod("Put").Value; s = .() { mA = 12, mB = 23 };
 Is(g.Invoke(s, 34).Get().Get<int>() == 1234); Is(g.Invoke(&s, 34).Get().Get<int>() == 1234);
 Is(p.Invoke(s, 34).Get().Get<int>() == 57 && s.mB == 23); Is(p.Invoke(&s, 34).Get().Get<int>() == 57 && s.mB == 57);
 Is(p.Invoke(.Create(&s), .Create(3)).Get().Get<int>() == 60 && s.mB == 60);
 var fb = ts.GetField("mB").Value; Variant nv = .Create(7); fb.SetValue(&s, nv); Is(s.mB == 7); fb.SetValue(s, 9); Is(s.mB == 7); fb.SetValue(&s, 9); Is(s.mB == 9);
 Variant hv = .Create(s); fb.SetValue(hv, 10); Is(hv.Get<S>().mB == 9 && s.mB == 9);
 Is(f.Invoke(null, 1, 2) case .Err); Is(p.Invoke((Object)null, 3) case .Err);
 return sBad == 0 ? 42 : 1; } }
