// expect: 0
// N35: a `T[?]` takes its length from text: `char8[?] a = "Abcd"`, a const
// String, `"Test".ToConstNativeW()` (with its ending 0), `char32[2](…)`.
using System;
using System.Interop;
class Program {
	const String cText = "Ab\n";
	static char8[?] sField = "field";
	public static int32 Main() {
		static c_wchar[?] wide = "Té\u{1F600}".ToConstNativeW();
		c_wchar* w = &wide;
		if (wide.Count != 4 || w[0] != 'T' || (int)w[1] != 0xE9 || (int)w[2] != 0x1F600 || (int)w[3] != 0) return 1;
		char8[?] a = "Abcd";
		char8[?] b = cText;
		if (a.Count != 4 || a[3] != 'd' || b.Count != 3 || b[2] != '\n') return 2;
		static char32[?] c = char32[2]('T', 'e');
		char32* p = &c;
		if (p[1] != 'e' || c.Count != 2) return 3;
		if (sField.Count != 5 || sField[4] != 'd') return 4;
		return 0;
	}
}
