// expect: 16
// N47: `.A | .B` and `b ? .A : .B` where the overload, or another argument of the `T`, says which enum they are of.
using System; using System.IO;
enum Other { Directories, Files }
enum A { O0, O2, Og } enum B { O0, O2, Og }
class D { public enum Fl { Files = 1, Directories = 2 }
 public static int En(StringView s) => 1; public static int En(StringView s, StringView w) => 2; public static int En(StringView s, Fl f) => 10 + (int)f; }
class Program {
	static int Add<T>(String n, T v, T isDef) where T : enum => (int)isDef;
	public static int32 Main() {
		int r = D.En("x", .Directories | .Files);
		bool rel = true; A a = .O0;
		r += Add("x", a, rel ? .O2 : .O0);
		r += Add("x", a, .Og);
		return (int32)r;
	}
}
