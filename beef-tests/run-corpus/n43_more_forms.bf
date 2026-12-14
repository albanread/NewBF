// expect: 42
// N43: extensions of a type with constants, what a `static` block holds as a
// delegate, what every object has without `this.`, an event's `Invoke`.
using System;
using System.Collections;

static { public static int Twice(int a) => a * 2; }

class Ring<T, N> where N : const int {
	public T[N] mItems;
	int mAt;
	public void Push(T v) { mItems[mAt % N] = v; mAt++; }
}

extension Ring<T, N> where T : operator T + T {
	public T Sum() {
		T all = default;
		for (let v in mItems) all += v;
		return all;
	}
}

extension Ring<T, N> where N : const int { public int Room => N; }

class Animal {
	public virtual void Show(String s) {
		s.Append("a ");
		GetType().GetName(s);
	}
	public override void ToString(String s) { s.Append("animal"); }
	public String Text() => ToString(.. new .());
	public bool Same(Animal o) => GetHashCode() == o.GetHashCode();
}
class Dog : Animal { }

class Program {
	static Event<delegate void()> sEvent ~ _.Dispose();
	static int sCalls;
	static void Run(delegate void() f) { f(); }
	static int Use(delegate int(int) f, int n) => f(n);

	static int Main() {
		let three = scope Ring<int, const 3>();
		for (int i in 1...5) three.Push(i);
		let two = scope Ring<float, 2>();
		two.Push(1.5f);
		two.Push(2);
		bool ok = three.Sum() == 12 && three.Room == 3 && two.Sum() == 3.5f && two.Room == 2;

		function int(int) f = => Twice;
		ok &= f(21) == 42 && Use(scope => Twice, 4) == 8;

		Animal a = scope Dog();
		let s = scope String();
		a.Show(s);
		let t = a.Text();
		ok &= s == "a Dog" && t == "animal" && a.Same(a) && !a.Same(scope Animal());
		delete t;

		sEvent.Add(new () => { sCalls++; });
		Run(scope => sEvent.Invoke);
		Run(=> sEvent);
		ok &= sCalls == 2;
		return ok ? 42 : 1;
	}
}
