// expect: 0
// N39: `String` overloads upstream has: a character or a place where only a
// view or a whole search was taken; `!x is T`; `for (a = 0, b = 0; …)`.
using System;

class Animal { }
class Dog : Animal { }
class Program {
	public static int32 Main() {
		String s = scope String("a=b=c");
		if (s.IndexOf('=', 2) != 3 || s.IndexOf('=', 4) != -1) return 1;
		if (s.IndexOf("=", 2) != 3 || s.IndexOf("B", true) != 2 || s.IndexOf("=C", 1, true) != 3) return 2;
		s.Insert(0, '<');
		s.Insert(s.Length, '>', 2);
		s.Insert(3, '-', 3);
		if (s != "<a=---b=c>>") return 3;
		if (!s.StartsWith('<') || !s.EndsWith('>') || s.StartsWith('a')) return 4;
		if (!s.Equals("<A=---B=C>>", .OrdinalIgnoreCase)) return 5;
		StringView v = "x.y.z";
		if (v.IndexOf(".", 2) != 3 || !v.StartsWith('x') || v.EndsWith('y')) return 6;
		if (Math.Max(5000000000, 3) != 5000000000) return 7;
		int big = 5000000001;
		if (Math.Clamp(big, 0, 5000000000) != 5000000000 || Math.Sign(-big) != -1) return 8;
		if (Math.Clamp(1.5, 0.0, 1.25) != 1.25) return 9;
		Animal a = scope Animal();
		Animal d = scope Dog();
		if (!d is Dog) return 10;
		if (!(!a is Dog)) return 11;
		int i, j;
		int sum = 0;
		for (i = 0, j = 10; i < 3; ++i, j += 2) sum += i * j;
		if (sum != 40) return 12;
		return 0;
	}
}
