// expect: 0
// N41: `{:L}` asks the value's own formatter, `{:Q}` puts a text in quotes.
using System;

struct Money : IFormattable {
	int mCents;
	public this(int cents) { mCents = cents; }
	public override void ToString(String s) { s.AppendF("{}c", mCents); }
	public void ToString(String s, String format, IFormatProvider provider) {
		if (format == "E") { s.AppendF("{}.{:D2}", mCents / 100, mCents % 100); }
		else { s.AppendF("<{}:{}>", format, mCents); }
	}
}
class Temp : IFormattable {
	public int mDeg = 20;
	public override void ToString(String s) { s.AppendF("{} deg", mDeg); }
	public virtual void ToString(String s, String format, IFormatProvider provider) { s.AppendF("{}{}", mDeg, format); }
}
class Warm : Temp {
	public override void ToString(String s, String format, IFormatProvider provider) { s.AppendF("warm {}", format); }
}
struct Plain { public int mA; public override void ToString(String s) { s.Append("plain"); } }

class Program {
	static void Log(String into, StringView format, params Object[] args) { into.AppendF(format, params args); }

	public static int32 Main() {
		int32 bad = 0;
		String s = scope .();
		Money m = .(1234);
		s.AppendF("{:E} {} {0:L}", m, m);
		if (s != "12.34 1234c <L:1234>") { bad |= 1; }
		s.Clear();
		Temp t = scope Warm();
		Object o = m;
		IFormattable f = t;
		s.AppendF("{:C}|{:E}|{:X}|{}", t, o, f, t);
		if (s != "warm C|12.34|warm X|20 deg") { bad |= 2; }
		s.Clear();
		Money? none = null;
		Money? some = m;
		Temp no = null;
		s.AppendF("{:E} {:E} {:E} {:E}", none, some, no, Plain());
		if (s != "null 12.34 null plain") { bad |= 4; }
		s.Clear();
		// A width asks it too, as upstream does.
		s.AppendF("[{,10:E}][{,-7:E}]", m, m);
		if (s != "[     12.34][12.34  ]") { bad |= 8; }
		s.Clear();
		s.Append($"{m:E} {m} {t:q}");
		if (s != "12.34 1234c warm q") { bad |= 16; }
		s.Clear();
		String quoted = "a\"b\n";
		StringView view = quoted;
		s.AppendF("{:Q} {:Q} {:Q}", quoted, view, "c");
		if (s != "\"a\\\"b\\n\" \"a\\\"b\\n\" \"c\"") { bad |= 32; }
		s.Clear();
		Log(s, "{:E} {:Q} {:D3} {}", m, quoted, 7, t);
		if (s != "12.34 \"a\\\"b\\n\" 007 20 deg") { bad |= 64; }
		return bad;
	}
}
