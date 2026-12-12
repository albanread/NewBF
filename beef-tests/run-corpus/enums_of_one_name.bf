// expect: 0
// N40: the enums of one name in two namespaces are two types: boxed, as type
// arguments and by name.
using System;
using System.Collections;

namespace Near
{
	enum Level { Low, High }
}
namespace Far
{
	enum Level { Low, High }
	enum Kind { One, Two }
	class Program
	{
		static bool Is<T>(Object o) => o is T;
		public static int Run()
		{
			Object a = scope box Level.Low;
			Object b = scope box Near.Level.Low;
			Level c = .High;
			Object d = scope box c;
			if (!(a is Level) || a is Near.Level || b is Level || !(b is Near.Level) || !(d is Level)) return 1;
			if (!Is<Level>(a) || Is<int8>(a) || Is<Kind>(a)) return 2;
			if (a.GetType() == b.GetType() || a.GetType() != typeof(Level) || b.GetType() != typeof(Near.Level) || typeof(List<Level>) == typeof(List<Near.Level>)) return 3;
			return 0;
		}
	}
}
class Program
{
	static int Main() => Far.Program.Run();
}
