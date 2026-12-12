// expect: 0
// N29: IComptimeTypeApply attributes run ApplyToType at compile time on
// each type they are on (positional and named arguments); its
// Compiler.EmitTypeBody and EmitAddInterface emit into that type, a class
// or a struct (which then boxes to the added interface).
using System;

namespace Demo
{
	class Program
	{
		[AttributeUsage(.All)]
		struct IFaceAAttribute : Attribute, IComptimeTypeApply
		{
			String mMemberName;
			int32 mInitVal;

			public int32 InitVal
			{
				set mut { mInitVal = value; }
			}

			public this(String memberName)
			{
				mMemberName = memberName;
				mInitVal = 0;
			}

			[Comptime]
			public void ApplyToType(Type type)
			{
				Compiler.EmitTypeBody(type, scope $"""
					public int32 m{mMemberName} = {mInitVal};
					public int32 GetVal{mMemberName}() => m{mMemberName};
					""");
			}
		}

		interface ISized
		{
			int Size();
		}

		struct SizedAttribute : Attribute, IComptimeTypeApply
		{
			[Comptime]
			public void ApplyToType(Type type)
			{
				Compiler.EmitTypeBody(type, "public int Size() => 42;\n");
				Compiler.EmitAddInterface(type, typeof(ISized));
			}
		}

		[IFaceA("C", InitVal=345)]
		class ClassA
		{
			public int mA = 123;
		}

		[IFaceA("D", InitVal=7), Sized]
		struct StructA
		{
			public int mA = 1;
		}

		[Sized]
		class ClassB
		{
		}

		static int SizeOf(ISized s) => s.Size();

		public static int32 Main()
		{
			int32 bad = 0;
			ClassA ca = scope .();
			if (ca.mC != 345 || ca.GetValC() != 345 || ca.mA != 123) { bad |= 1; }
			StructA sa = .();
			if (sa.mD != 7 || sa.GetValD() != 7) { bad |= 2; }
			if (sa.Size() != 42) { bad |= 4; }
			ClassB cb = scope .();
			if (SizeOf(cb) != 42) { bad |= 8; }
			if (SizeOf(sa) != 42) { bad |= 16; }
			return bad;
		}
	}
}
