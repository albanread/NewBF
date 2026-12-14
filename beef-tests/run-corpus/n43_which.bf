// expect: 42
// N43: which of the methods of one name `=> M` is, where a list, a table, an
// array, a tuple or a cast says it; `case .A(var ref x)`; `v < .One(3)`; the
// operators of a struct that may be null, and of one and a `Result` of it.
using System;
using System.Collections;
using System.Diagnostics;

namespace Which;

enum Mark
{
	case Dot(float x, int weight);
	case Line(int length);

	public void Grow() mut
	{
		switch (this)
		{
		case .Dot(var ref x, var ref weight):
			x += 0.5f;
			weight *= 2;
		case .Line(var ref length):
			length++;
		}
	}

	public int Size
	{
		get
		{
			switch (this)
			{
			case .Dot(?, var weight): weight += 100; return weight;
			case .Line(let length): return length;
			}
		}
	}
}

struct Coin
{
	public int worth;
	public this(int n) { worth = n; }
	public static Coin Penny => .(1);
	public static Coin Of(int n) => .(n);
	public static Coin operator +(Coin a, Coin b) => .(a.worth + b.worth);
	public static bool operator ==(Coin a, Coin b) => a.worth == b.worth;
	public static int operator <=>(Coin a, Coin b) => a.worth <=> b.worth;
}

struct Ticks : int
{
	public static Result<Ticks> Make(int n)
	{
		if (n < 0) return .Err;
		return (Ticks)n;
	}
}

static class Steps
{
	public static int Up(int a) => a + 1;
	public static float Up(float a) => a + 2;
	public static double Up(double a) => a + 3;
}

class Program
{
	static int sBad;
	static void Is(double got, double want, int line = Compiler.CallerLineNum)
	{
		if (got == want) return;
		Console.WriteLine("line {}: {} and not {}", line, got, want);
		sBad++;
	}

	static double Use(function double(double) f, int times = 1)
	{
		double v = 0;
		for (int i < times) v = f(v);
		return v;
	}

	static double UseAll(params function double(double)[] all)
	{
		double v = 0;
		for (let f in all) v = f(v);
		return v;
	}

	static double UseOne(delegate float(float) f) => f(0);

	static int Main()
	{
		let list = scope List<function double(double)>();
		list.Add(=> Steps.Up);
		list.Add(=> Math.Sqrt);
		Is(list[0](1), 4);
		Is(list[1](9), 3);
		let table = scope Dictionary<String, function double(double)>() { ("up", => Steps.Up), ("less", (x) => x - 1) };
		table["root"] = => Math.Sqrt;
		Is(table["root"](table["up"](table["less"](2))), 2);
		let held = scope Dictionary<String, delegate double(double)>();
		held["cos"] = scope => Math.Cos;
		Is(held["cos"](0), 1);
		function double(double)[2] two = .(=> Steps.Up, => Math.Abs);
		Is(two[1](two[0](-7)), 4);
		(function double(double) f, int n) pair = (=> Steps.Up, 2);
		Is(pair.f(pair.n), 5);
		bool yes = list.Count > 0;
		function double(double) some = yes ? => Steps.Up : null;
		Is(some(1), 4);
		Is(Use(=> Steps.Up), 3);
		Is(Use(=> Steps.Up, 3), 9);
		Is(Use((function double(double))=> Steps.Up), 3);
		Is(UseAll(=> Steps.Up, => Steps.Up), 6);
		Is(UseOne(scope => Steps.Up), 2);
		Is(Use(=> Math.Cos), 1);

		Mark m = .Dot(1, 4);
		m.Grow();
		m.Grow();
		Is(m.Size, 116);
		Is(m.Size, 116);
		if (m case .Dot(var ref x, ?)) x = 7;
		if (m case .Dot(let x, ?)) Is(x, 7);
		let marks = scope List<Mark>() { .Line(1), .Line(2) };
		for (var mark in ref marks)
			if (mark case .Line(var ref length)) length *= 10;
		Is(marks[0].Size + marks[1].Size, 30);
		Result<int> r = .Ok(5);
		switch (r)
		{
		case .Ok(var ref v): v++;
		case .Err:
		}
		Is(r.Value, 6);

		Coin c = .(2);
		Is(c < .Of(3) ? 1 : 0, 1);
		Is((c + .Of(3)).worth, 5);
		Is((c + .Penny).worth, 3);
		Coin? a = Coin(3);
		Coin? b = null;
		Is(a == Coin(3) ? 1 : 0, 1);
		Is(a == b ? 1 : 0, 0);
		Is(b != b ? 1 : 0, 0);
		Is(a < b ? 1 : 0, 0);
		Is(a < Coin(4) ? 1 : 0, 1);
		Coin? sum = a + Coin(4);
		Is(sum.Value.worth, 7);
		sum = a + b;
		Is(sum.HasValue ? 1 : 0, 0);
		StringView? name = "ann";
		Is(name == "ann" ? 1 : 0, 1);

		Ticks t = (.)3;
		Is(t < Ticks.Make(4) ? 1 : 0, 1);
		Is(t == Ticks.Make(3) ? 1 : 0, 1);
		Is((int)(t + Ticks.Make(3)), 6);
		TimeSpan second = TimeSpan.FromSeconds(1);
		Is(second < .FromSeconds(2) ? 1 : 0, 1);
		let watch = scope Stopwatch(true);
		Is(watch.Elapsed < second ? 1 : 0, 1);
		return sBad == 0 ? 42 : 1;
	}
}
