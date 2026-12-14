// NewBF corlib — composite formatting (N7): `String.AppendF`, `String.Format`,
// `Console.Write/WriteLine(fmt, …)`. The format grammar is upstream Beef's
// (BeefLibs corlib String.AppendF, MIT, Copyright (c) 2019 BeefyTech LLC):
// `{index[,alignment][:format]}`, `{{` / `}}` for literal braces; a positive
// alignment right-aligns in that width, a negative one left-aligns. Numeric
// formats: `X`/`x` hex, `D` decimal, both with an optional minimum digit
// count (`X8`, `D3`); for the rest see `FormatOther`.
//
// Upstream takes `params Object[]` and boxes each argument; here the
// compiler wraps each `params FormatArg[]` argument in
// this variant instead (lower.rs `make_format_arg`): numbers, bools and chars
// by value, a String by reference, any other object rendered through its own
// `ToString(String)` into an owned String.
struct FormatArg {
	public int32 mKind;    // 0 signed, 1 unsigned, 2 float, 3 bool, 4 char8, 5 String, 6 none, 7 char8*, 8 char16/char32
	public int32 mBits;
	public int64 mInt;
	public double mFloat;
	public String mStr;
	public bool mOwned;
	public char8* mCStr;
	/// N41: what a format with text calls instead (FormatOwn.bf), or null.
	public void* mOwn;
}

class NumberFormat {
	[LinkName("newbf_f64_format")]
	static extern int32 F64Format(double v, int32 prec, char8* buf, int32 cap);
	[LinkName("newbf_f64_parse")]
	static extern int32 F64Parse(char8* p, int32 len, double* outV);
	[LinkName("newbf_f32_parse")]
	static extern int32 F32Parse(char8* p, int32 len, double* outV);

	public static void AppendUInt(String outStr, uint64 v, int minDigits) {
		char8* buf = Internal.Malloc(24);
		int n = 0;
		uint64 x = v;
		while (x != 0 || n == 0) {
			buf[n] = (char8)((int)(x % 10) + 48);
			x = x / 10;
			n = n + 1;
		}
		for (int i = n; i < minDigits; i++) { outStr.Append('0'); }
		while (n > 0) {
			n = n - 1;
			outStr.Append(buf[n]);
		}
		Internal.Free(buf);
	}

	public static void AppendInt(String outStr, int64 v, int minDigits) {
		if (v < 0) {
			outStr.Append('-');
			NumberFormat.AppendUInt(outStr, (uint64)(0 - v), minDigits);
		} else {
			NumberFormat.AppendUInt(outStr, (uint64)v, minDigits);
		}
	}

	public static void AppendHex(String outStr, uint64 v, int minDigits, bool upper) {
		char8* buf = Internal.Malloc(24);
		int n = 0;
		uint64 x = v;
		while (x != 0 || n == 0) {
			int d = (int)(x & 15);
			if (d < 10) {
				buf[n] = (char8)(d + 48);
			} else if (upper) {
				buf[n] = (char8)(d + 55);
			} else {
				buf[n] = (char8)(d + 87);
			}
			x = x >> 4;
			n = n + 1;
		}
		for (int i = n; i < minDigits; i++) { outStr.Append('0'); }
		while (n > 0) {
			n = n - 1;
			outStr.Append(buf[n]);
		}
		Internal.Free(buf);
	}

	// Decimal digits with an optional sign and surrounding spaces into `v`:
	// 0 ok, 1 no digits, 2 a bad character, 3 overflow.
	public static int32 ParseInt(StringView s, bool allowNeg, out int64 v) {
		v = 0;
		int i = 0;
		int n = s.Length;
		while (i < n && (s[i] == ' ' || s[i] == '\t')) { i = i + 1; }
		while (n > i && (s[n - 1] == ' ' || s[n - 1] == '\t' || s[n - 1] == '\r' || s[n - 1] == '\n')) { n = n - 1; }
		bool neg = false;
		if (i < n && (s[i] == '-' || s[i] == '+')) {
			neg = s[i] == '-';
			if (neg && !allowNeg) { return 2; }
			i = i + 1;
		}
		if (i >= n) { return 1; }
		int64 acc = 0;
		while (i < n) {
			char8 c = s[i];
			// `'` between digits is upstream's separator.
			if (c == '\'' && i + 1 < n && s[i + 1] != '\'') { i = i + 1; continue; }
			if (c < '0' || c > '9') { return 2; }
			int64 d = (int64)c - 48;
			if (acc > (9223372036854775807 - d) / 10) { return 3; }
			acc = acc * 10 + d;
			i = i + 1;
		}
		if (neg) { acc = 0 - acc; }
		v = acc;
		return 0;
	}

	// N31: an integer in `s` per `style` (hex with `.AllowHexSpecifier`,
	// an optional `0x`/`0X` after the sign). 0 ok, 1 no value, 2 a bad
	// character, 3 overflow; the magnitude in `v`, the sign in `neg`.
	public static int32 ParseStyled(StringView s, NumberStyles style, bool allowNeg, out uint64 v, out bool neg) {
		v = 0;
		neg = false;
		bool hex = ((int)style & 0x600) != 0;
		int i = 0;
		int n = s.Length;
		while (i < n && (s[i] == ' ' || s[i] == '\t')) { i = i + 1; }
		while (n > i && (s[n - 1] == ' ' || s[n - 1] == '\t' || s[n - 1] == '\r' || s[n - 1] == '\n')) { n = n - 1; }
		if (i < n && (s[i] == '-' || s[i] == '+')) {
			neg = s[i] == '-';
			if (neg && !allowNeg) { return 2; }
			i = i + 1;
		}
		if (hex && i + 1 < n && s[i] == '0' && (s[i + 1] == 'x' || s[i + 1] == 'X')) {
			i = i + 2;
		}
		if (i >= n) { return 1; }
		uint64 acc = 0;
		uint64 radix = hex ? 16 : 10;
		while (i < n) {
			char8 c = s[i];
			if (c == '\'' && i + 1 < n && s[i + 1] != '\'') { i = i + 1; continue; }
			uint64 d = 0;
			if (c >= '0' && c <= '9') { d = (uint64)c - 48; }
			else if (hex && c >= 'a' && c <= 'f') { d = (uint64)c - 87; }
			else if (hex && c >= 'A' && c <= 'F') { d = (uint64)c - 55; }
			else { return 2; }
			if (acc > (0xFFFFFFFFFFFFFFFF - d) / radix) { return 3; }
			acc = acc * radix + d;
			i = i + 1;
		}
		if (allowNeg) {
			if (neg && acc > 0x8000000000000000) { return 3; }
			if (!neg && acc > 0x7FFFFFFFFFFFFFFF) { return 3; }
		}
		v = acc;
		return 0;
	}

	// `prec < 0`: the shortest round-trip text (`-2` for a float32 value);
	// `-3` and `-4` (a float32) are the "R" format. 309 digits and 64 decimals
	// fit (the buffer was 64 bytes, which cut `1e70:F2` short).
	public static void AppendFloat(String outStr, double v, int32 prec) {
		int32 cap = 400;
		if (prec > 64) { cap = cap + prec % 10000; }
		char8* buf = Internal.Malloc((int)cap);
		int32 n = NumberFormat.F64Format(v, prec, buf, cap);
		for (int32 i = 0; i < n; i++) { outStr.Append(buf[i]); }
		Internal.Free(buf);
	}

	public static bool ParseFloat(char8* p, int len, int32 bits, out double v) {
		double* r = Internal.Malloc(8);
		bool ok = false;
		if (bits == 32) {
			ok = NumberFormat.F32Parse(p, (int32)len, r) != 0;
		} else {
			ok = NumberFormat.F64Parse(p, (int32)len, r) != 0;
		}
		v = 0;
		if (ok) { v = r[0]; }
		Internal.Free(r);
		return ok;
	}

	// The digit count after a format letter (`X8` → 8), or `dflt`.
	public static int SpecDigits(String spec, int dflt) {
		if (spec.Length() < 2) { return dflt; }
		int n = 0;
		for (int i = 1; i < spec.Length(); i++) {
			char8 c = spec[i];
			if (c < '0' || c > '9') { return dflt; }
			n = n * 10 + (int)c - 48;
		}
		return n;
	}

	// N37: the formats beside `X`, `D` and `R`, with upstream's answers
	// (NumberFormatter.bf): `F2` fixed-point, `N2` the same in groups of
	// three, `P1` per cent, `E6` exponential, and the patterns `0`, `#`, `.`
	// and `,` (`0.00`, `#,##0.##`). What is none of them stops the program
	// with its text, as upstream's "The specified format is invalid"; it was
	// ignored.
	public static void BadFormat(String spec) {
		String msg = scope String("The specified format is invalid: ");
		msg.Append(spec);
		Runtime.FatalError(msg);
	}

	// `-12.50`: an integer (`bits` 0 or 1 for an unsigned one) or a float.
	public static void AppendFixed(String outStr, int64 i, double v, int32 bits, int32 prec) {
		if (bits > 1) {
			// The runtime's: +10000 a float32, which has 7 digits, not 15.
			int32 how = prec;
			if (bits == 32) { how = prec + 10000; }
			NumberFormat.AppendFloat(outStr, v, how);
			return;
		}
		if (bits == 1) { NumberFormat.AppendUInt(outStr, (uint64)i, 0); } else { NumberFormat.AppendInt(outStr, i, 0); }
		if (prec > 0) { outStr.Append('.'); }
		for (int32 k = 0; k < prec; k++) { outStr.Append('0'); }
	}

	// `text` (as AppendFixed gives it) with a `,` between groups of three
	// digits, at least `minInt` digits before the point (0: no lone `0`) and
	// no zeros at the end beyond `minDec` decimals.
	public static void AppendGrouped(String outStr, String text, bool group, int minInt, int minDec) {
		int at = 0;
		int n = text.Length();
		if (n > 0 && text[0] == '-') { outStr.Append('-'); at = 1; }
		int dot = at;
		while (dot < n && text[dot] != '.') { dot++; }
		int digits = dot - at;
		if (minInt == 0 && digits == 1 && text[at] == '0') { at++; digits = 0; }
		int total = digits;
		if (minInt > total) { total = minInt; }
		for (int left = total; left > 0; left--) {
			if (left > digits) { outStr.Append('0'); } else { outStr.Append(text[dot - left]); }
			if (group && left > 1 && (left - 1) % 3 == 0) { outStr.Append(','); }
		}
		int end = n;
		while (end > dot + 1 + minDec && text[end - 1] == '0') { end--; }
		if (end <= dot + 1) { return; }
		for (int k = dot; k < end; k++) { outStr.Append(text[k]); }
	}

	// `0.00`, `#,##0.##`: false when `spec` is no such pattern.
	static bool FormatPattern(String outStr, int64 i, double v, int32 bits, String spec) {
		int minInt = 0;
		int dec = 0;
		int minDec = 0;
		bool group = false;
		bool point = false;
		for (int k = 0; k < spec.Length(); k++) {
			char8 c = spec[k];
			if (c == '.' && !point) {
				point = true;
			} else if (c == ',' && !point && k > 0 && k + 1 < spec.Length() && spec[k + 1] != '.') {
				group = true;
			} else if (c == '0' || c == '#') {
				if (point) {
					dec++;
					if (c == '0') { minDec = dec; }
				} else if (c == '0' || minInt > 0) {
					minInt++;
				}
			} else {
				return false;
			}
		}
		String text = scope String();
		NumberFormat.AppendFixed(text, i, v, bits, (int32)dec);
		NumberFormat.AppendGrouped(outStr, text, group, minInt, minDec);
		return true;
	}

	// `bits`: 0 a signed integer, 1 an unsigned one, 32 or 64 a float.
	static void FormatOther(String outStr, int64 i, double v, int32 bits, String spec) {
		char8 c = spec[0];
		if (c >= 'a' && c <= 'z') { c = (char8)((int)c - 32); }
		int prec = NumberFormat.SpecDigits(spec, -1);
		if (c >= 'A' && c <= 'Z' && prec < 0 && spec.Length() > 1) { c = '0'; }
		if (c == 'F') {
			if (prec < 0) { prec = 2; }
			NumberFormat.AppendFixed(outStr, i, v, bits, (int32)prec);
		} else if (c == 'N') {
			if (prec < 0) { prec = 2; }
			String text = scope String();
			NumberFormat.AppendFixed(text, i, v, bits, (int32)prec);
			NumberFormat.AppendGrouped(outStr, text, true, 1, prec);
		} else if (c == 'P') {
			if (prec < 0) { prec = 2; }
			String text = scope String();
			if (bits > 1) {
				NumberFormat.AppendFixed(text, i, v * 100, bits, (int32)prec);
			} else {
				NumberFormat.AppendFixed(text, i * 100, v, bits, (int32)prec);
			}
			NumberFormat.AppendGrouped(outStr, text, true, 1, prec);
			outStr.Append(" %");
		} else if (c == 'E') {
			if (prec < 0) { prec = 6; }
			double d = v;
			if (bits == 0) { d = (double)i; } else if (bits == 1) { d = (double)(uint64)i; }
			// The runtime's: +20000 is the exponential format.
			int32 how = (int32)prec + 20000;
			if (bits == 32) { how = how + 10000; }
			String text = scope String();
			NumberFormat.AppendFloat(text, d, how);
			if (spec[0] == 'e') { text.Replace("E", "e"); }
			outStr.Append(text);
		} else if ((c < 'A' || c > 'Z') && NumberFormat.FormatPattern(outStr, i, v, bits, spec)) {
		} else if (sMore != null) {
			sMore(outStr, i, v, bits, spec);
		} else {
			NumberFormat.BadFormat(spec);
		}
	}

	// N43: the other formats, where FormatMore.bf is read.
	public static function void(String, int64, double, int32, String) sMore;

	public static void FormatInt(String outStr, int64 v, bool unsigned, int32 bits, String spec) {
		if (spec == null) { NumberFormat.FormatInt(outStr, v, unsigned, bits, ""); return; }
		char8 c = 'D';
		if (spec.Length() > 0) { c = spec[0]; }
		if (c == 'X' || c == 'x') {
			uint64 u = (uint64)v;
			if (bits < 64) { u = u & (((uint64)1 << (uint64)bits) - 1); }
			NumberFormat.AppendHex(outStr, u, NumberFormat.SpecDigits(spec, 0), c == 'X');
		} else if ((c != 'D' && c != 'd' || spec.Length() > 1 && NumberFormat.SpecDigits(spec, -1) < 0) && !((c == 'G' || c == 'g') && spec.Length() == 1)) {
			NumberFormat.FormatOther(outStr, v, 0, unsigned ? 1 : 0, spec);
		} else if (unsigned) {
			NumberFormat.AppendUInt(outStr, (uint64)v, NumberFormat.SpecDigits(spec, 0));
		} else {
			NumberFormat.AppendInt(outStr, v, NumberFormat.SpecDigits(spec, 0));
		}
	}

	public static void FormatFloat(String outStr, double v, int32 bits, String spec) {
		if (spec == null) { NumberFormat.FormatFloat(outStr, v, bits, ""); return; }
		int32 prec = -1;
		if (bits == 32) { prec = -2; }
		if (spec.Length() > 0 && spec[0] == 'R') {
			prec = -3;
			if (bits == 32) { prec = -4; }
		} else if (spec.Length() > 0 && spec != "G") {
			if (v != v || v - v != 0) {
				// NaN and the infinities have one text.
				NumberFormat.AppendFloat(outStr, v, -1);
				return;
			}
			NumberFormat.FormatOther(outStr, 0, v, bits == 32 ? 32 : 64, spec);
			return;
		}
		NumberFormat.AppendFloat(outStr, v, prec);
	}

	/// N25: one `$"…{x}…"` hole of a type `String.Append` has no overload for
	/// (a float, a struct, an object): formatted as `{}` would.
	public static void AppendArg(String outStr, FormatArg a) {
		String spec = scope String();
		NumberFormat.FormatArgTo(outStr, a, spec);
		if (a.mOwned) { delete a.mStr; }
	}

	/// N34: one hole with a format, `{x:X4}` or `{x,-8:F2}`: `align` is the
	/// width, negative to pad on the right.
	public static void AppendArgFormat(String outStr, FormatArg a, char8* format, int align) {
		String spec = scope String();
		spec.Append(format);
		String item = scope String();
		NumberFormat.FormatArgTo(item, a, spec);
		if (a.mOwned) { delete a.mStr; }
		for (int p = item.Length(); p < align; p++) { outStr.Append(' '); }
		outStr.Append(item);
		for (int p = item.Length(); p < -align; p++) { outStr.Append(' '); }
	}

	static void FormatOwnTo(String outStr, FormatArg a, String spec) {
		FormatArg b = a;
		function void(String, FormatArg*, String) own = (.)a.mOwn;
		own(outStr, &b, spec);
	}

	public static void FormatArgTo(String outStr, FormatArg a, String spec) {
		if (a.mOwn != null && spec.Length() > 0) {
			NumberFormat.FormatOwnTo(outStr, a, spec);
			return;
		}
		if (a.mKind == 0) {
			NumberFormat.FormatInt(outStr, a.mInt, false, a.mBits, spec);
		} else if (a.mKind == 1) {
			NumberFormat.FormatInt(outStr, a.mInt, true, a.mBits, spec);
		} else if (a.mKind == 2) {
			NumberFormat.FormatFloat(outStr, a.mFloat, a.mBits, spec);
		} else if (a.mKind == 3) {
			outStr.Append(a.mInt != 0);
		} else if (a.mKind == 4) {
			outStr.Append((char8)a.mInt);
		} else if (a.mKind == 5) {
			if (a.mStr == null) {
				outStr.Append("null");
			} else {
				outStr.Append(a.mStr);
			}
		} else if (a.mKind == 7) {
			if (a.mCStr == null) { outStr.Append("null"); } else { outStr.Append(a.mCStr); }
		} else if (a.mKind == 8) {
			NumberFormat.AppendChar32(outStr, (uint32)a.mInt);
		}
	}

	/// N37: a `char16` or `char32`, as UTF-8.
	public static void AppendChar32(String outStr, uint32 c) {
		if (c < 0x80) {
			outStr.Append((char8)c);
		} else if (c < 0x800) {
			outStr.Append((char8)(0xC0 | (c >> 6)));
			outStr.Append((char8)(0x80 | (c & 0x3F)));
		} else if (c < 0x10000) {
			outStr.Append((char8)(0xE0 | (c >> 12)));
			outStr.Append((char8)(0x80 | ((c >> 6) & 0x3F)));
			outStr.Append((char8)(0x80 | (c & 0x3F)));
		} else {
			outStr.Append((char8)(0xF0 | (c >> 18)));
			outStr.Append((char8)(0x80 | ((c >> 12) & 0x3F)));
			outStr.Append((char8)(0x80 | ((c >> 6) & 0x3F)));
			outStr.Append((char8)(0x80 | (c & 0x3F)));
		}
	}

	static void BadHoles(StringView fmt) {
		String msg = new String("Unhandled error in result: bad format string or too few arguments: ");
		msg.Append(fmt);
		Runtime.FatalError(msg);
	}

	// Upstream's AppendF grammar over `args`; frees the owned renderings.
	public static void AppendFormat(String outStr, StringView fmt, FormatArg[] args) {
		int i = 0;
		int n = fmt.Length;
		String spec = scope String();
		String item = scope String();
		// N25: `{}` (no index) takes the next argument, as upstream's
		// `autoArgIdx`; an explicit `{n}` does not move it.
		int autoIdx = 0;
		while (i < n) {
			char8 c = fmt[i];
			if (c == '{' && i + 1 < n && fmt[i + 1] == '{') {
				outStr.Append('{');
				i = i + 2;
			} else if (c == '}' && i + 1 < n && fmt[i + 1] == '}') {
				outStr.Append('}');
				i = i + 2;
			} else if (c == '{') {
				i = i + 1;
				int idx = 0;
				if (i < n && fmt[i] >= '0' && fmt[i] <= '9') {
					while (i < n && fmt[i] >= '0' && fmt[i] <= '9') {
						idx = idx * 10 + (int)fmt[i] - 48;
						i = i + 1;
					}
				} else {
					idx = autoIdx;
					autoIdx = autoIdx + 1;
				}
				int align = 0;
				bool left = false;
				if (i < n && fmt[i] == ',') {
					i = i + 1;
					while (i < n && fmt[i] == ' ') { i = i + 1; }
					if (i < n && fmt[i] == '-') { left = true; i = i + 1; }
					while (i < n && fmt[i] >= '0' && fmt[i] <= '9') {
						align = align * 10 + (int)fmt[i] - 48;
						i = i + 1;
					}
				}
				spec.Clear();
				if (i < n && fmt[i] == ':') {
					i = i + 1;
					while (i < n && fmt[i] != '}') {
						spec.Append(fmt[i]);
						i = i + 1;
					}
				}
				// N37: upstream's AppendF is an error then, and its callers
				// do not look: the program ends.
				if (i >= n || fmt[i] != '}') { BadHoles(fmt); }
				if (idx >= args.Count) { BadHoles(fmt); }
				i = i + 1;   // the closing '}'
				item.Clear();
				// (Upstream asks a formatter for a width too.)
				if (align != 0 && args[idx].mOwn != null) {
					NumberFormat.FormatOwnTo(item, args[idx], spec);
				} else {
					NumberFormat.FormatArgTo(item, args[idx], spec);
				}
				if (!left) {
					for (int p = item.Length(); p < align; p++) { outStr.Append(' '); }
				}
				outStr.Append(item);
				if (left) {
					for (int p = item.Length(); p < align; p++) { outStr.Append(' '); }
				}
			} else {
				if (c == '}') { BadHoles(fmt); }
				outStr.Append(c);
				i = i + 1;
			}
		}
		for (int k = 0; k < args.Count; k++) {
			if (args[k].mOwned) { delete args[k].mStr; }
		}
	}
}

// N40: a pointer that is printed, as upstream's System.Pointer (Pointer.bf)
// shows it: `(int*)0x1'0460A2B4`, and a `void*` without its type. The checks
// put it around the pointer.
struct __NewBFPointer {
	void* mVal;
	char8* mType;
	public this(void* val, char8* type) { mVal = val; mType = type; }

	public override void ToString(String strBuffer) {
		if (mType != null) { strBuffer.Append("("); strBuffer.Append(StringView(mType)); strBuffer.Append(")"); }
		uint64 v = (uint64)(int)mVal;
		strBuffer.Append("0x");
		NumberFormat.AppendHex(strBuffer, v >> 32, 1, true);
		strBuffer.Append("'");
		NumberFormat.AppendHex(strBuffer, v & 0xFFFFFFFF, 8, true);
	}
}

// N45: a pointer in an `Object` or an interface, as upstream's
// System.Pointer<T>. The checks put it around the pointer. It has the
// interfaces of a struct that it points to, which then act on that struct.
struct __NewBFPtr<T> : IHashable {
	public T* mVal;
	char8* mType;
	public static __NewBFPtr<T> Of(T* p, char8* type) { __NewBFPtr<T> r = .(); r.mVal = p; r.mType = type; return r; }
	public static T* In(Object o) {
		if (o == null) { return null; }
		if (!(o is __NewBFPtr<T>)) { Runtime.FatalError("Unable to cast the object to a pointer of this type"); }
		return ((__NewBFPtr<T>)o).mVal;
	}
	public int GetHashCode() { return (int)(void*)mVal; }
	public override void ToString(String strBuffer) { __NewBFPointer((void*)mVal, mType).ToString(strBuffer); }
}
