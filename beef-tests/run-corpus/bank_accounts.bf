// expect: 42
// N41: accounts with properties, constants, static counters, an indexer by two keys, errors as an enum, and undo.
using System;
using System.Collections;

namespace Bank;

enum Trouble { case Unknown(int id); case TooLittle(int64 short); case Closed; }

struct Money : this(int64 mPence)
{
	public static Self operator+(Self a, Self b) => .(a.mPence + b.mPence);
	public static Self operator-(Self a, Self b) => .(a.mPence - b.mPence);
	public static Self operator-(Self a) => .(-a.mPence);
	public static int operator<=>(Self a, Self b) => a.mPence <=> b.mPence;
	public static Self operator*(Self a, double f) => .((int64)Math.Round(a.mPence * f));
	public static implicit operator Money(int pounds) => .((int64)pounds * 100);
	public override void ToString(String s)
	{
		if (mPence < 0) s.Append('-');
		int64 p = Math.Abs(mPence);
		s.AppendF("{}.{:D2}", p / 100, p % 100);
	}
}

class Account
{
	static int sNext = 100;
	public readonly int mId = ++sNext;
	public String Owner { get; private set; } = new .() ~ delete _;
	public Money Balance { get; private set; }
	public bool IsClosed { get; set; }
	public const Money cFree = .(0);

	[AllowAppend]
	public this(StringView owner) { Owner.Set(owner); }

	public Result<Money, Trouble> Add(Money m)
	{
		if (IsClosed) return .Err(.Closed);
		Money to = Balance + m;
		if (to < 0) return .Err(.TooLittle(-to.mPence));
		Balance = to;
		return to;
	}
}

class Ledger
{
	struct Entry { public int mFrom, mTo; public Money mAmount; }
	List<Account> mAccounts = new .() ~ DeleteContainerAndItems!(_);
	List<Entry> mDone = new .() ~ delete _;
	public int Steps { get => mDone.Count; }

	public Result<Account, Trouble> this[int id]
	{
		get
		{
			for (let a in mAccounts) if (a.mId == id) return a;
			return .Err(.Unknown(id));
		}
	}
	public Money this[int a, int b] => this[a].Value.Balance + this[b].Value.Balance;

	public int Open(StringView owner, Money first)
	{
		Account a = new .(owner);
		a.Add(first).IgnoreError();
		mAccounts.Add(a);
		return a.mId;
	}

	public Result<void, Trouble> Move(int from, int to, Money m, bool keep = true)
	{
		Account a = Try!(this[from]), b = Try!(this[to]);
		if (b.IsClosed) return .Err(.Closed);
		Try!(a.Add(-m));
		Try!(b.Add(m));
		if (keep) mDone.Add(.() { mFrom = from, mTo = to, mAmount = m });
		return .Ok;
	}

	public bool Undo()
	{
		if (mDone.IsEmpty) return false;
		let e = mDone.PopBack();
		return Move(e.mTo, e.mFrom, e.mAmount, false) case .Ok;
	}
}

class Program
{
	static void Note(String log, Result<void, Trouble> r)
	{
		switch (r)
		{
		case .Ok: log.Append("ok ");
		case .Err(.Unknown(let id)): log.AppendF("?{} ", id);
		case .Err(.TooLittle(let n)) when n > 1000: log.Append("far ");
		case .Err(.TooLittle(let n)): log.AppendF("short{} ", n);
		case .Err: log.Append("closed ");
		}
	}

	public static int32 Main()
	{
		int bad = 0;
		Ledger l = scope .();
		int ann = l.Open("Ann", 10), bob = l.Open("Bob", .(250));
		String log = scope .();
		Note(log, l.Move(ann, bob, 4));
		Note(log, l.Move(ann, bob, .(601)));
		Note(log, l.Move(bob, ann, 400));
		Note(log, l.Move(bob, 7, 1));
		l[bob].Value.IsClosed = true;
		Note(log, l.Move(ann, bob, 1));
		l[bob].Value.IsClosed = false;
		if (log != "ok short1 far ?7 closed ") { Console.WriteLine(log); bad++; }
		String s = scope .();
		s.AppendF("{} {} {} {}", l[ann].Value.Balance, l[bob].Value.Balance, l[ann, bob], l[ann].Value.Balance * 1.055);
		if (s != "6.00 6.50 12.50 6.33") { Console.WriteLine(s); bad++; }
		if (!l.Undo() || l.Undo() || l.Steps != 0) bad++;
		if (l[ann].Value.Balance != 10 || bob != ann + 1 || l[ann].Value.Owner != "Ann") bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
