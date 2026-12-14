// expect: 5
// N47: 'p case .A(let x)' where p points to the enum.
using System; using System.Collections;
class P { public enum V { case None; case Git(StringView url, int ver); } public V v = .Git("u", 4); public V* Get(bool b) => b ? &v : null; }
class Program { public static int32 Main() { let p = scope P(); var s = p.Get(true); if (s != null) { if (s case .Git(let url, let ver)) return (int32)(ver + url.Length); } return 0; } } // 5
