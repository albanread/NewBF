// NewBF corlib: types with a formatter of their own (N41), as upstream's
// System.IFormattable and System.IFormatProvider (BeefLibs corlib, MIT,
// Copyright (c) 2019 BeefyTech LLC). `{:L}` of such a value calls its
// `ToString(out, "L", null)`, and `{:Q}` of a text puts it in quotes. Read
// only by a program that names them.
interface IFormatProvider {
	Object GetFormat(Type formatType);
}

interface IFormattable {
	void ToString(String outString, String format, IFormatProvider formatProvider);
}

// The compiler puts these in a FormatArg (lower.rs, `make_format_arg`);
// `target` is what a function value is called with last.
static class FormatOwn {
	/// Of an object, or of a value in its box: `mInt` is where it is.
	public static void Of(String outStr, FormatArg* a, String spec, void* target) {
		Object o = Internal.UnsafeCastToObject((void*)(int)a.mInt);
		IFormattable f = o as IFormattable;
		if (f != null) { f.ToString(outStr, spec, null); } else { outStr.Append(a.mStr); }
	}

	public static void Text(String outStr, FormatArg* a, String spec, void* target) {
		StringView v = default;
		if (a.mKind == 7 && a.mCStr != null) { v = .(a.mCStr); }
		else if (a.mStr != null) { v = .(a.mStr); }
		else { outStr.Append("null"); return; }
		if (spec == "Q") { v.QuoteString(outStr); } else { outStr.Append(v); }
	}

	/// The same for objects that were in a `params` array already.
	public static void Fill(Object* objs, int n, FormatArg* args) {
		for (int i = 0; i < n; i++) {
			if (args[i].mKind != 5) { continue; }
			if (objs[i] is String) {
				args[i].mOwn = (void*)(function void(String, FormatArg*, String, void*))=> FormatOwn.Text;
			} else if (objs[i] is IFormattable) {
				args[i].mInt = (int64)(int)Internal.UnsafeCastToPtr(objs[i]);
				args[i].mOwn = (void*)(function void(String, FormatArg*, String, void*))=> FormatOwn.Of;
			}
		}
	}
}

// N44: the numbers as an `IFormattable`.
extension Int8 : IFormattable { public static void ToString(int8 self, String outStr, String format, IFormatProvider provider) { ToString(self, outStr, format == null ? "" : format); } }
extension UInt8 : IFormattable { public static void ToString(uint8 self, String outStr, String format, IFormatProvider provider) { ToString(self, outStr, format == null ? "" : format); } }
extension Int16 : IFormattable { public static void ToString(int16 self, String outStr, String format, IFormatProvider provider) { ToString(self, outStr, format == null ? "" : format); } }
extension UInt16 : IFormattable { public static void ToString(uint16 self, String outStr, String format, IFormatProvider provider) { ToString(self, outStr, format == null ? "" : format); } }
extension Int32 : IFormattable { public static void ToString(int32 self, String outStr, String format, IFormatProvider provider) { ToString(self, outStr, format == null ? "" : format); } }
extension UInt32 : IFormattable { public static void ToString(uint32 self, String outStr, String format, IFormatProvider provider) { ToString(self, outStr, format == null ? "" : format); } }
extension Int64 : IFormattable { public static void ToString(int64 self, String outStr, String format, IFormatProvider provider) { ToString(self, outStr, format == null ? "" : format); } }
extension UInt64 : IFormattable { public static void ToString(uint64 self, String outStr, String format, IFormatProvider provider) { ToString(self, outStr, format == null ? "" : format); } }
extension Float : IFormattable {}
extension Double : IFormattable {}
