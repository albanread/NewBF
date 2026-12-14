// NewBF corlib: System.TypeCode (N46): what kind of type a Type is, by upstream
// Beef's names and numbers (BeefLibs, MIT, Copyright (c) 2019 BeefyTech LLC).
namespace System
{
	enum TypeCode : uint8
	{
		None, CharPtr, StringId, Pointer, NullPtr, Self, Dot, Var,
		Let, Boolean, Int8, UInt8, Int16, UInt16, Int24, UInt24,
		Int32, UInt32, Int40, UInt40, Int48, UInt48, Int56, UInt56,
		Int64, UInt64, Int128, UInt128, Int, UInt, IntUnknown, UIntUnknown,
		Char8, Char16, Char32, Float, Double, Float2, Float4, Int32_4,
		Bool2, Bool4, V128, Object, Interface, Struct, Enum, TypeAlias,
		Extension, FloatX1, FloatX2, FloatX3, FloatX4, DoubleX1, DoubleX2, DoubleX3,
		DoubleX4, Int64X2, Int64X3, Int64X4,
	}

	static class TypeCodes
	{
		public static TypeCode Of(Type type)
		{
			if (type.IsEnum) return TypeCode.Enum;
			if (type.IsPointer) return TypeCode.Pointer;
			if (type.IsInterface) return TypeCode.Interface;
			if (type.IsObject) return TypeCode.Object;
			if (type.IsSizedArray) return TypeCode.None;
			if (!type.IsPrimitive) return TypeCode.Struct;
			String name = scope String();
			type.GetName(name);
			if (name == "bool") return TypeCode.Boolean;
			if (name == "int8") return TypeCode.Int8;
			if (name == "uint8") return TypeCode.UInt8;
			if (name == "int16") return TypeCode.Int16;
			if (name == "uint16") return TypeCode.UInt16;
			if (name == "int32") return TypeCode.Int32;
			if (name == "uint32") return TypeCode.UInt32;
			if (name == "int64") return TypeCode.Int64;
			if (name == "uint64") return TypeCode.UInt64;
			if (name == "int") return TypeCode.Int;
			if (name == "uint") return TypeCode.UInt;
			if (name == "char8") return TypeCode.Char8;
			if (name == "char16") return TypeCode.Char16;
			if (name == "char32") return TypeCode.Char32;
			if (name == "float") return TypeCode.Float;
			if (name == "double") return TypeCode.Double;
			return TypeCode.None;
		}
	}

	extension Type
	{
		public TypeCode TypeCode { get { return TypeCodes.Of(this); } }
	}
}
