// expect: 0
// N30: IComptimeMethodApply. An attribute implementing it runs
// ApplyToMethod at compile time on each method it is on: the MethodInfo
// gives the method's name, parameter names and count, and return type, and
// Compiler.EmitMethodEntry/EmitMethodExit add code that runs on entry and
// on return (the result is `@return`; here only methods with parameters
// log it).
using System;
using System.Reflection;

namespace Demo
{
	class Program
	{
		[AttributeUsage(.Method)]
		struct LogAttribute : Attribute, IComptimeMethodApply
		{
			public static String gLog = new .() ~ delete _;
			String mTag;

			public this(String tag) { mTag = tag; }

			[Comptime]
			public void ApplyToMethod(MethodInfo method)
			{
				String emit = scope $"LogAttribute.gLog.AppendF($\"{mTag} {method}";
				for (var i < method.ParamCount)
					emit.AppendF($" {{ {method.GetParamName(i)} }}");
				emit.Append("\\n\");");
				Compiler.EmitMethodEntry(method, emit);
				if (method.ParamCount > 0)
					Compiler.EmitMethodExit(method, "LogAttribute.gLog.AppendF($\"= {@return}\\n\");");
			}
		}

		[Log("call")]
		static int Add(int a, int b)
		{
			return a + b;
		}

		[Log("void")]
		static void Hello()
		{
		}

		public int mBase = 100;

		[Log("inst")]
		public int Offset(int x) { return mBase + x; }

		public static int32 Main()
		{
			int32 bad = 0;
			if (Add(2, 3) != 5) { bad |= 1; }
			Hello();
			Program p = scope .();
			if (p.Offset(7) != 107) { bad |= 2; }
			if (LogAttribute.gLog != "call Demo.Program.Add(int a, int b) 2 3\n= 5\nvoid Demo.Program.Hello()\ninst Demo.Program.Offset(int x) 7\n= 107\n") { bad |= 4; }
			return bad;
		}
	}
}
