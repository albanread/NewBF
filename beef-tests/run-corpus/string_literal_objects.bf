// expect: 0
// A string literal is one `String`, the program's own: a getter that returns
// one makes nothing that leaks, and the same text is the same object.
using System;

class Named {
	public bool mOn;
	public String Name { get { return "named"; } }
	public String Kind => mOn ? "on" : "off";
	public String Pick(int n) { return n == 0 ? "zero" : n == 1 ? "one" : null; }
	public static String Make() { return "made"; }
}

class Program {
	static String sText = "static";

	static int LengthOf(String s) => s.Length;

	static int32 Main() {
		int32 bad = 0;
		Named n = scope Named();
		if (!(n.Name === n.Name) || !(Named.Make() === Named.Make())) { bad |= 1; }
		if (n.Name != "named" || n.Kind != "off") { bad |= 2; }
		n.mOn = true;
		if (n.Kind != "on" || !(n.Kind === n.Kind)) { bad |= 4; }
		if (n.Pick(0) != "zero" || n.Pick(1) != "one" || n.Pick(2) != null) { bad |= 8; }
		int sum = 0;
		for (int i < 100000) { sum += LengthOf("four") + n.Name.Length; }
		if (sum != 900000) { bad |= 16; }
		// A String made from one is the program's to change and delete.
		String own = new String("abc");
		own.Append("def");
		if (own != "abcdef" || sText != "static") { bad |= 32; }
		delete own;
		String copy = scope String(n.Name);
		copy.Append('!');
		if (copy != "named!" || n.Name != "named") { bad |= 64; }
		StringView v = "view";
		if (v.Length != 4 || v != "view") { bad |= 128; }
		if (LengthOf("with\0nul") != 8) { bad |= 256; }
		return bad;
	}
}
