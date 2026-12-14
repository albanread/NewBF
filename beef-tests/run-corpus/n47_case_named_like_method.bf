// expect: 14
// N47: a case, M.Write(x), where the library has a generic method of that name.
using System; using System.IO;
enum M { case Write(String s); case Move(int a); case Q; }
class Program { static int H(M m) { switch (m) { case .Write("hi"): return 10; case .Write(let s): return s.Length; default: return 1; } }
 public static int32 Main() { let x = Path.DirectorySeparatorChar; let s = scope StreamWriter(); return (int32)(H(.Write("hi")) + H(M.Write("hey")) + H(.Q)); } } // 14
