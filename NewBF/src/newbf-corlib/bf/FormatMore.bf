// NewBF corlib: the formats of numbers that few programs use (N43), as
// upstream's NumberFormatter has them: `{:G3}`, `{:C}`, and patterns with parts
// for negative numbers and zero (`+0;-0;none`), texts, `%`, an exponent, or a
// comma at the end for thousands. Read by a program with such a format.
static class FormatMore {
	static this() { NumberFormat.sMore = => FormatMore.Format; }

	static void Format(String outStr, int64 i, double v, int32 bits, String spec) {
		char8 c = spec[0];
		if (c >= 'a' && c <= 'z') { c = (char8)((int)c - 32); }
		int prec = NumberFormat.SpecDigits(spec, -1);
		if (prec < 0 && spec.Length() > 1) { c = '0'; }
		if (c == 'G') {
			double d = v;
			if (bits == 0) { d = (double)i; } else if (bits == 1) { d = (double)(uint64)i; }
			FormatMore.AppendGeneral(outStr, d, prec <= 0 ? (bits == 32 ? 7 : 15) : prec);
		} else if (c == 'C') {
			if (prec < 0) { prec = 2; }
			String text = scope String();
			NumberFormat.AppendFixed(text, i, v, bits, (int32)prec);
			bool neg = text[0] == '-';
			outStr.Append(neg ? "(\u{a4}" : "\u{a4}");
			if (neg) { text.Remove(0, 1); }
			NumberFormat.AppendGrouped(outStr, text, true, 1, prec);
			if (neg) { outStr.Append(')'); }
		} else if (c >= 'A' && c <= 'Z') {
			NumberFormat.BadFormat(spec);
		} else {
			FormatMore.FormatCustom(outStr, i, v, bits, spec);
		}
	}

	// `d` rounded to `digits` digits, without zeros at the end: as an integer
	// or a fraction, or with an exponent where that has too many.
	static void AppendGeneral(String outStr, double d, int digits) {
		String text = scope String();
		int exp = FormatMore.Digits(text, d, digits);
		while (text.Length() > 1 && text[text.Length() - 1] == '0') { text.Remove(text.Length() - 1, 1); }
		if (d < 0) { outStr.Append('-'); }
		int n = text.Length();
		if (d != 0 && (exp >= digits || exp < -4)) {
			outStr.Append(text[0]);
			if (n > 1) { outStr.Append('.'); }
			for (int k = 1; k < n; k++) { outStr.Append(text[k]); }
			outStr.Append(exp < 0 ? "E-" : "E+");
			NumberFormat.AppendInt(outStr, exp < 0 ? -exp : exp, 2);
			return;
		}
		if (exp < 0) { outStr.Append("0."); }
		for (int k = exp + 1; k < 0; k++) { outStr.Append('0'); }
		for (int k = 0; k < n || k <= exp; k++) {
			if (k == exp + 1 && k > 0) { outStr.Append('.'); }
			outStr.Append(k < n ? text[k] : '0');
		}
	}

	// The first `digits` digits of `d`, rounded; gives the exponent of the first.
	static int Digits(String text, double d, int digits) {
		String all = scope String();
		NumberFormat.AppendFloat(all, d, (int32)digits - 1 + 20000);
		int exp = 0;
		bool neg = false;
		bool after = false;
		for (int k = 0; k < all.Length(); k++) {
			char8 c = all[k];
			if (c == 'E') { after = true; }
			else if (after && c == '-') { neg = true; }
			else if (c >= '0' && c <= '9') {
				if (after) { exp = exp * 10 + (int)c - 48; } else { text.Append(c); }
			}
		}
		return neg ? -exp : exp;
	}

	// The part of `spec` for a positive number, a negative one or zero, as
	// `0;(0);none` has them; `neg` is false where the part says it itself.
	static void Section(String part, String spec, bool zero, ref bool neg) {
		String[3] parts = .(scope .(), scope .(), scope .());
		int at = 0;
		char8 quote = 0;
		for (int k = 0; k < spec.Length(); k++) {
			char8 c = spec[k];
			bool plain = k == 0 || spec[k - 1] != '\\';
			if ((c == '"' || c == '\'') && plain) { quote = quote == 0 ? c : (char8)0; }
			if (c == ';' && quote == 0 && plain && at < 3) {
				at++;
				if (at == 3) { break; }
				continue;
			}
			parts[at].Append(c);
		}
		int of = 0;
		if (zero && at >= 2 && !parts[2].IsEmpty) { of = 2; }
		else if (neg && !zero && at >= 1 && !parts[1].IsEmpty) { of = 1; neg = false; }
		part.Append(parts[of]);
	}

	// N43: any other pattern: parts for negative numbers and zero, texts in it,
	// `%`, an exponent, a comma at the end for thousands.
	static void FormatCustom(String outStr, int64 i, double v, int32 bits, String all) {
		bool zero = bits > 1 ? v == 0 : i == 0;
		bool neg = bits > 1 ? v < 0 : bits == 0 && i < 0;
		String spec = scope String();
		FormatMore.Section(spec, all, zero, ref neg);
		int ints = 0, sharps = 0, decs = 0, minDec = 0, exps = 0, commas = 0, scale = 0;
		bool group = false, point = false, expSign = false, sharp = true, inExp = false;
		for (int k = 0; k < spec.Length(); k++) {
			char8 c = spec[k];
			if (c == '\\') { k++; continue; }
			if (c == '\'' || c == '"') {
				k++;
				while (k < spec.Length() && spec[k] != c) { k++; }
				continue;
			}
			if (c == '0' || c == '#') {
				if (c == '0') { sharp = false; }
				if (inExp) { exps++; }
				else if (point) { decs++; if (c == '0') { minDec = decs; } }
				else {
					ints++;
					if (sharp) { sharps++; }
					if (commas > 0) { group = true; }
					commas = 0;
				}
				continue;
			}
			inExp = false;
			if (c == '.') { point = true; }
			else if (c == ',' && !point && ints > 0) { commas++; }
			else if (c == '%') { scale += 2; }
			else if ((c == 'E' || c == 'e') && exps == 0 && k + 1 < spec.Length()) {
				char8 d = spec[k + 1];
				bool signed = d == '+' || d == '-';
				if (signed && k + 2 < spec.Length()) { d = spec[k + 2]; }
				if (d == '0') {
					expSign = spec[k + 1] == '+';
					inExp = true;
					if (signed) { k++; }
				}
			}
		}
		scale -= commas * 3;

		String text = scope String();
		int exp = 0;
		if (exps > 0) {
			double d = v;
			if (bits == 0) { d = (double)i; } else if (bits == 1) { d = (double)(uint64)i; }
			String digits = scope String();
			exp = FormatMore.Digits(digits, d, Math.Max(ints + decs, 1)) - ints + 1;
			if (zero) { exp = 0; }
			text.Append(digits);
			if (decs > 0) { text.Insert(ints, "."); }
			sharps = 0;
		} else if (scale > 0 && bits < 2) {
			NumberFormat.AppendFixed(text, i, v, bits, 0);
			if (!zero) { for (int k = 0; k < scale; k++) { text.Append('0'); } }
			if (decs > 0) { text.Append('.'); }
			for (int k = 0; k < decs; k++) { text.Append('0'); }
		} else if (scale != 0) {
			double d = v;
			if (bits == 0) { d = (double)i; } else if (bits == 1) { d = (double)(uint64)i; }
			for (int k = 0; k < scale; k++) { d = d * 10; }
			for (int k = 0; k > scale; k--) { d = d / 10; }
			NumberFormat.AppendFixed(text, 0, d, 64, (int32)decs);
		} else {
			NumberFormat.AppendFixed(text, i, v, bits, (int32)decs);
		}
		if (text.Length() > 0 && text[0] == '-') { text.Remove(0, 1); }
		int dot = 0;
		while (dot < text.Length() && text[dot] != '.') { dot++; }
		int end = text.Length();
		while (end > dot + 1 + minDec && text[end - 1] == '0') { end--; }
		if (ints == sharps && dot == 1 && text[0] == '0') { text.Remove(0, 1); dot = 0; end--; }
		while (dot < ints - sharps) { text.Insert(0, "0"); dot++; end++; }

		if (neg) { outStr.Append('-'); }
		int at = 0, seen = 0;
		bool after = false;
		for (int k = 0; k < spec.Length(); k++) {
			char8 c = spec[k];
			if (c == '\\') {
				k++;
				if (k < spec.Length()) { outStr.Append(spec[k]); }
			} else if (c == '\'' || c == '"') {
				k++;
				while (k < spec.Length() && spec[k] != c) { outStr.Append(spec[k]); k++; }
			} else if (c == '0' || c == '#') {
				if (after) {
					if (at < end) { outStr.Append(text[at]); at++; }
					continue;
				}
				seen++;
				while (dot - at > ints - seen) {
					outStr.Append(text[at]);
					at++;
					if (group && dot > at && (dot - at) % 3 == 0) { outStr.Append(','); }
				}
			} else if (c == '.') {
				if (!after && end > dot + 1) { outStr.Append('.'); }
				if (!after) { at = dot + 1; }
				after = true;
			} else if ((c == 'E' || c == 'e') && exps > 0) {
				outStr.Append(c);
				if (exp < 0) { outStr.Append('-'); } else if (expSign) { outStr.Append('+'); }
				NumberFormat.AppendInt(outStr, exp < 0 ? -exp : exp, exps);
				k++;
				while (k < spec.Length() && (spec[k] == '0' || spec[k] == '#' || spec[k] == '+' || spec[k] == '-')) { k++; }
				k--;
				exps = 0;
			} else if (c != ',') {
				outStr.Append(c);
			}
		}
	}
}
