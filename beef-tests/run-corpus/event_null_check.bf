// expect: 15
// N6: `e == null` / `e != null` on an event is its emptiness (the C# guard
// before raising), and on a delegate value (here a generic `Action<int32>`)
// the null test of its code pointer.
class Button {
	public event Action<int32> Clicked;
	public int32 Fire(int32 v) {
		if (Clicked == null) return 0;
		Clicked(v);
		return 1;
	}
}
class Program {
	static int32 sGot = 0;
	static void Take(int32 v) { Program.sGot += v; }
	public static int32 Main() {
		Button b = new Button();
		int32 r = b.Fire(4);                    // empty: 0
		if (b.Clicked != null) { return -1; }
		b.Clicked += Program.Take;
		if (null == b.Clicked) { return -2; }
		r += b.Fire(4) * 10;                    // 10, sGot = 4
		b.Clicked -= Program.Take;
		if (b.Clicked != null) { return -3; }
		Action<int32> a = null;
		if (a != null) { return -4; }
		a = Program.Take;
		if (a == null) { return -5; }
		a(1);                                    // sGot = 5
		delete b;
		return r + sGot;                         // 10 + 5
	}
}
