// expect: 0
// N36: a value in an `Object` keeps its type: `is`, `as`, `GetType`, casts
// back, `scope box` and `new box`, through interfaces too, under the memory
// guard.
using System;
using System.Collections;

interface IFace { int Get() mut; }

struct StructA : IFace {
	public int mA = 100;
	public int Get() mut { mA += 1000; return mA; }
}
struct Plain { public int32 mX; public float mY; public void ToString(String s) { s.Append("plain "); s.Append(mX); } }
struct Other { public int mZ; }
enum Colour { Red, Green = 5, Blue }
enum Shape { case Dot; case Circle(int r); }
class Animal { public int mLegs = 4; }
class Dog : Animal { public virtual int Bark() => 1; }
class Named { public void ToString(String s) { s.Append("named"); } public int GetHashCode() { return 77; } }
delegate int IntOp(int a, int b);

class Program {
	static int Kind(Object o) {
		if (o is int32) { return 1; }
		if (o is int) { return 2; }
		if (o is float) { return 3; }
		if (o is bool) { return 4; }
		if (o is Colour) { return 5; }
		if (o is Plain) { return 6; }
		if (o is String) { return 7; }
		if (o is Dog) { return 8; }
		if (o is Animal) { return 9; }
		if (o is Shape) { return 10; }
		if (o is delegate int(int a, int b)) { return 11; }
		if (o is List<int>) { return 12; }
		if (o == null) { return 13; }
		return 0;
	}
	static int Count(params Object[] args) {
		int n = 0;
		for (let a in args) { n = n * 10 + Kind(a); }
		return n;
	}
	static bool Is<T>(Object o) { return o is T; }
	static Object Same(Object o) { return o; }

	public static int32 Main() {
		int32 bad = 0;
		int32 i32 = 7;
		Object o = i32;
		if (!(o is int32) || o is int || (int32)o != 7) { bad |= 1; }
		o = 12;
		if (!(o is int) || (int)o != 12) { bad |= 1; }
		Plain p; p.mX = 3; p.mY = 2.5f;
		o = p;
		p.mX = 4;
		Plain q = (Plain)o;
		if (q.mX != 3 || q.mY != 2.5f || !(o is Plain) || o is Other) { bad |= 2; }
		Colour c = .Green;
		o = c;
		if (!(o is Colour) || o is int || (Colour)o != .Green) { bad |= 4; }
		Shape sh = .Circle(9);
		o = sh;
		if (!(o is Shape) || !((Shape)o case .Circle(9))) { bad |= 8; }

		// `as` gives a `T?`.
		o = 2.5f;
		float? f = o as float?;
		int? n = o as int?;
		if (!f.HasValue || f.Value != 2.5f || n.HasValue) { bad |= 16; }
		Object none = null;
		if (none is int || none is Dog || none is Object || (none as int?).HasValue || (none as Dog) != null) { bad |= 32; }

		// GetType, also of a class with no virtual method.
		o = c;
		if (o.GetType() != typeof(Colour)) { bad |= 64; }
		o = 1.5;
		if (o.GetType() != typeof(double) || Same(p).GetType() != typeof(Plain) || Same(true).GetType() != typeof(bool)) { bad |= 64; }
		Animal an = scope Animal();
		Dog dog = scope Dog();
		if (Same(an).GetType() != typeof(Animal) || Same(dog).GetType() != typeof(Dog)) { bad |= 128; }
		if (!(Same(an) is Animal) || Same(an) is Dog || (Same(dog) as Animal).mLegs != 4) { bad |= 128; }

		List<int> l = scope List<int>();
		delegate int(int a, int b) dlg = scope (a, b) => a * b;
		int r = Count(i32, 1, 1.0f, true);
		if (r != 1234) { bad |= 256; }
		r = Count(c, p, "text", dog, an);
		if (r != 56789) { bad |= 256; }
		if (Kind(sh) != 10 || Kind(dlg) != 11 || Kind(l) != 12 || Kind(null) != 13) { bad |= 512; }

		// A delegate in an object.
		o = dlg;
		delegate int(int, int) back = (.)o;
		if (back(6, 7) != 42 || o is delegate int(float a, float b)) { bad |= 1024; }
		let back2 = (delegate int(int x, int y))o;
		if (back2(2, 3) != 6) { bad |= 1024; }

		// Boxes that live on.
		var held = scope box i32;
		IFace iface;
		StructA sa = .();
		{
			var boxed = scope:: box sa;
			iface = boxed;
		}
		if (iface.Get() != 1100 || iface.Get() != 2100 || sa.mA != 100) { bad |= 2048; }
		Object heap = new box sa;
		IFace hi = (IFace)heap;
		if (hi.Get() != 1100 || ((StructA)heap).mA != 1100 || ((StructA)hi).mA != 1100) { bad |= 4096; }
		delete heap;
		if (!(held is int32)) { bad |= 4096; }
		var str = scope box "Test";
		if (str != "Test") { bad |= 4096; }

		if (!Is<int>(5) || Is<int16>(5) || !Is<Plain>(p) || !Is<Dog>(dog) || !Is<Animal>(dog)) { bad |= 8192; }

		// Object's own methods go to the object's class.
		String s = scope String();
		Same(p).ToString(s); s.Append(' ');
		Same(c).ToString(s); s.Append(' ');
		Same(-5).ToString(s); s.Append(' ');
		Same(scope Named()).ToString(s); s.Append(' ');
		Same(an).ToString(s); s.Append(' ');
		Same("txt").ToString(s);
		if (s != "plain 4 Green -5 named Animal txt") { bad |= 16384; }
		if (Same(scope Named()).GetHashCode() != 77 || Same(33).GetHashCode() != 33) { bad |= 16384; }
		s.Clear();
		Object hole = c;
		s.AppendF("{} {}", hole, Same(2.5));
		if (s != "Green 2.5") { bad |= 32768; }
		// A `T?`, a tuple, and what is stored in a collection.
		n = 4;
		Object full = n;
		n = null;
		Object empty = n;
		if (!(full is int) || (int)full != 4 || empty != null) { bad |= 65536; }
		(int, float) tup = (1, 2);
		o = tup;
		if (!(o is (int, float)) || o is (int, int) || (((int, float))o).1 != 2) { bad |= 65536; }
		List<Object> many = scope .();
		many.Add(1); many.Add("s"); many.Add(c);
		if (!(many[0] is int) || !(many[1] is String) || !(many[2] is Colour)) { bad |= 131072; }
		c = .Blue;
		o = c;
		Colour again = (.)o;
		if (again != .Blue) { bad |= 131072; }

		// An `int32` goes to `Append(int)`, not to `Append(char8)`.
		s.Clear();
		s.Append(i32);
		if (s != "7") { bad |= 32768; }
		return bad;
	}
}
