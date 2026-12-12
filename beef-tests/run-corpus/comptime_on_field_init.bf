// expect: 0
// N30: IOnFieldInit. An attribute implementing it runs OnFieldInit at
// compile time on each field it is on (in a type or in a namespace's static
// block); the FieldInfo gives the field's name and declaring type, and
// Compiler.EmitTypeBody emits into that type.
using System;
using System.Reflection;

namespace Emitters
{
	[AttributeUsage(.Field | .StaticField)]
	struct EmitConstAttribute : Attribute, IOnFieldInit
	{
		int mVal;
		public this(int val) { mVal = val; }

		[Comptime]
		public void OnFieldInit(FieldInfo fieldInfo, Self* prev)
		{
			Compiler.EmitTypeBody(fieldInfo.DeclaringType, scope $"public const int {fieldInfo.Name}Emit = {mVal};");
		}
	}

	static
	{
		[EmitConst(678)]
		public static int sGlobal = 1;
	}
}

using Emitters;

namespace Demo
{
	class Program
	{
		class Holder
		{
			[EmitConst(42)]
			public int mA = 5;
			[EmitConst(7)]
			public static int sB = 3;
		}

		public static int32 Main()
		{
			int32 bad = 0;
			if (Holder.mAEmit != 42 || Holder.sBEmit != 7) { bad |= 1; }
			if (sGlobalEmit != 678 || sGlobal != 1) { bad |= 2; }
			Holder h = scope .();
			if (h.mA != 5 || Holder.sB != 3) { bad |= 4; }
			return bad;
		}
	}
}
