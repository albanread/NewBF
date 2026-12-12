// expect: 0
// N35: members that return `ref T` (a property, a method, an event): read,
// assigned, compound-assigned, passed by `ref`. Also wide character
// literals and `"text".Length`.
using System;
class Box {
	public int mVal = 3;
	public ref int ValRef => ref mVal;
	public ref int Pick(bool first, ref int other) { if (first) return ref mVal; return ref other; }
}
class Program {
	static Event<Action> sEvent ~ _.Dispose();
	public static ref Event<Action> EventProp { get => ref sEvent; set => sEvent = value; };
	static int sA = 5;
	public static ref int RefVal => ref sA;
	static void Twice(ref int v) { v *= 2; }
	public static int32 Main() {
		RefVal += 4;
		if (sA != 9 || RefVal != 9) return 1;
		RefVal = 20;
		Twice(ref RefVal);
		if (sA != 40) return 2;
		Box b = scope .();
		b.ValRef++;
		b.ValRef += 10;
		if (b.mVal != 14) return 3;
		int other = 1;
		b.Pick(false, ref other) = 50;
		b.Pick(true, ref other) -= 4;
		if (other != 50 || b.mVal != 10) return 4;
		int copy = b.ValRef;
		copy++;
		if (b.mVal != 10) return 5;
		EventProp += new () => { sA = 100; };
		EventProp();
		if (sA != 100) return 6;
		char16 w = '\u{416}';
		char32 x = '\u{1F600}';
		if ((int)w != 0x416 || (int)x != 0x1F600 || sizeof(decltype('\u{416}')) != 2) return 7;
		if ("abcd".Length != 4) return 8;
		return 0;
	}
}
