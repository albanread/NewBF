// expect: 42
// N43: enums with statics, constants, a static constructor, mixins, types and
// interfaces of their own, whose cases are numbers or have values. (One whose
// cases have values was a number with any of these, and had no `.Case(…)`.)
// A mixin that names what its own condition declares; `M(.. scope .())` where
// other arguments are left out.
using System;
using System.Collections;

namespace EnumMore;

interface IShown
{
	void Show(String to, int indent = 0);
	int Weight { get; }
}

enum Value : IShown, IDisposable
{
	case None;
	case Number(double n);
	case Text(String s);
	case List(List<Value> items);

	public const int cMost = 3;
	public static Value Zero = .Number(0);
	static int sMade = 1;
	static List<int> sSizes = new .() ~ delete _;

	static this()
	{
		sMade += 10;
		sSizes.Add(cMost);
	}

	public struct Count { public int n = 7; }

	public static int Made => sMade;
	public static Value Of(StringView s)
	{
		sMade++;
		sSizes.Add(s.Length);
		return .Text(new String(s));
	}
	public static int Sizes { get { int n = 0; for (let s in sSizes) n += s; return n; } }

	public int Weight
	{
		get
		{
			switch (this)
			{
			case .None: return 0;
			case .Number: return 1;
			case .Text(let s): return s.Length;
			case .List(let l): int n = 0; for (let v in l) n += v.Weight; return n;
			}
		}
	}

	public void Show(String to, int indent = 0)
	{
		to.Append(' ', indent);
		switch (this)
		{
		case .None: to.Append("none");
		case .Number(let n): to.AppendF("{}", n);
		case .Text(let s): to.Append(s);
		case .List(let l): for (let v in l) v.Show(to, 1);
		}
	}

	public void Dispose() mut
	{
		switch (this)
		{
		case .Text(let s): delete s;
		case .List(let l): for (var v in ref l) v.Dispose(); delete l;
		default:
		}
		this = .None;
	}
}

enum Day
{
	Monday, Friday, Sunday;

	public const int cCount = 3;
	public static Day Best = .Friday;
	public static String sName = "day";
	static int sAsked;
	public static int Asked { get { return ++sAsked; } }
	public bool IsBest => this == Best;
}

extension Day
{
	public static int sMore = cCount * 2;
}

class Tally
{
	public Dictionary<String, int> mSeen = new .() ~ delete _;
	mixin Count(String key)
	{
		if (mSeen.TryAdd(key, let at, let value)) { *value = 0; }
		(*value)++;
	}
	public void Add(String s) { Count!(s); }
}

class Program
{
	static int sBad;
	static void Is(int have, int want, int line = Compiler.CallerLineNum)
	{
		if (have == want) return;
		Console.WriteLine("line {}: {} and not {}", line, have, want);
		sBad++;
	}
	static int[Day.cCount] sDays;
	static int Weigh(IShown s) => s.Weight;
	static int WeighAny<T>(T s) where T : IShown => s.Weight;

	static int Main()
	{
		Value v = .List(new .() { .Number(1.5), Value.Of("ab"), .None });
		defer v.Dispose();
		Is(v.Weight, 3);
		Is(Weigh(v), 3);
		Is(WeighAny(v), 3);
		if (!(v.Show(.. scope .()) == " 1.5 ab none")) sBad++;
		IShown shown = v;
		if (shown.Show(.. scope .(), 1) != "  1.5 ab none") sBad++;
		Is(Value.Made, 12);
		Is(Value.Sizes, 5);
		Is(Value.cMost, 3);
		Is(Value.Count().n, 7);
		Is(Value.Zero case .Number(0) ? 1 : 0, 1);
		Value z = .Zero;
		Is(z.Weight, 1);

		Is(sDays.Count, 3);
		Day d = .Best;
		Is(d.IsBest ? 1 : 0, 1);
		Day.Best = .Sunday;
		Is(d.IsBest ? 1 : 0, 0);
		Is(Day.Asked + Day.Asked, 3);
		Is(Day.sMore, 6);
		Is(Day.sName.Length, 3);
		switch (3) { case Day.cCount: default: sBad++; }

		let t = scope Tally();
		t.Add("a");
		t.Add("b");
		t.Add("a");
		Is(t.mSeen["a"], 2);
		return sBad == 0 ? 42 : 1;
	}
}
