// expect: 42
// N41: rabbits and foxes on a grid, with its own random numbers, checked for being repeatable.
using System;
using System.Collections;

struct Point : this(int x, int y), IHashable
{
	public static Point operator+(Point a, Point b) => .(a.x + b.x, a.y + b.y);
	public int GetHashCode() => x * 31 + y;
}

[AllowDuplicates]
enum Heading : uint8 { North, East, South, West, Count = 4 }

extension Heading
{
	public Point Step { get { switch (this) { case .North: return .(0, -1); case .East: return .(1, 0); case .South: return .(0, 1); default: return .(-1, 0); } } }
}

struct Dice
{
	uint32 mSeed;
	public this(uint32 seed) { mSeed = seed; }
	public int Roll(int n) mut
	{
		mSeed ^= mSeed << 13;
		mSeed ^= mSeed >> 17;
		mSeed ^= mSeed << 5;
		return (int)(mSeed % (uint32)n);
	}
}

abstract class Animal
{
	public Point mAt;
	public int mFood;
	public bool mDead;
	public virtual char8 Letter => '?';
	public abstract void Act(World w);
	protected bool Move(World w, Heading h)
	{
		Point to = w.Wrap(mAt + h.Step);
		if (!w.mGrid.TryAdd(to, this))
			return false;
		w.mGrid.Remove(mAt);
		mAt = to;
		return true;
	}
}

class Rabbit : Animal
{
	public override char8 Letter => 'r';
	public override void Act(World w)
	{
		Point was = mAt;
		if (Move(w, (Heading)w.mDice.Roll((.)Heading.Count)) && ++mFood >= 4)
		{
			mFood = 0;
			w.Add(new Rabbit(), was);
		}
	}
}

class Fox : Animal
{
	public this() { mFood = 6; }
	public override char8 Letter => 'F';
	public override void Act(World w)
	{
		if (--mFood < 0)
		{
			mDead = true;
			return;
		}
		for (Heading h = .North; h < .Count; h++)
		{
			Point p = w.Wrap(mAt + h.Step);
			if (w.mGrid.TryGetValue(p, let a) && (var r = a as Rabbit) && !r.mDead)
			{
				r.mDead = true;
				w.mGrid.Remove(p);
				mFood += 4;
				Point was = mAt;
				Move(w, h);
				if (mFood > 12)
				{
					mFood -= 6;
					w.Add(new Fox(), was);
				}
				return;
			}
		}
		Move(w, (Heading)w.mDice.Roll(4));
	}
}

class World
{
	const int cWide = 16, cHigh = 8;
	public Dictionary<Point, Animal> mGrid = new .() ~ delete _;
	public List<Animal> mAll = new .() ~ DeleteContainerAndItems!(_);
	List<Animal> mBorn = new .() ~ delete _;
	public Dice mDice;

	public this(uint32 seed)
	{
		mDice = .(seed);
		for (int i < 20) Add(new Rabbit(), .(mDice.Roll(cWide), mDice.Roll(cHigh)));
		for (int i < 5) Add(new Fox(), .(mDice.Roll(cWide), mDice.Roll(cHigh)));
		Settle();
	}
	public Point Wrap(Point p) => .((p.x + cWide) % cWide, (p.y + cHigh) % cHigh);
	public void Add(Animal a, Point at)
	{
		a.mAt = at;
		if (mGrid.TryAdd(at, a)) mBorn.Add(a);
		else delete a;
	}
	void Settle() { mAll.AddRange(mBorn); mBorn.Clear(); }
	public void Step()
	{
		for (let a in mAll)
			if (!a.mDead) a.Act(this);
		Settle();
		for (let a in mAll)
		{
			if (!a.mDead) continue;
			if (mGrid.TryGetValue(a.mAt, let b) && a === b) mGrid.Remove(a.mAt);
			@a.Remove();
			delete a;
		}
	}
	public (int rabbits, int foxes) Count
	{
		get
		{
			(int rabbits, int foxes) c = default;
			for (let a in mAll)
				if (a is Fox) c.foxes++; else c.rabbits++;
			return c;
		}
	}
	public void Draw(String o)
	{
		for (int y < cHigh)
		{
			for (int x < cWide) o.Append(mGrid.TryGetValue(.(x, y), let a) ? a.Letter : '.');
			o.Append('\n');
		}
	}
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		World a = scope .(2463534242), b = scope .(2463534242), c = scope .(99);
		String sa = scope .(), sb = scope .(), sc = scope .();
		for (int i < 40)
		{
			a.Step(); b.Step(); c.Step();
			if (a.mAll.Count != a.mGrid.Count) { bad++; break; }
		}
		a.Draw(sa); b.Draw(sb); c.Draw(sc);
		if (sa != sb || sa == sc) bad++;
		if (a.Count != b.Count || a.Count.rabbits + a.Count.foxes != a.mAll.Count) bad++;
		int letters = 0;
		for (let ch in sa.RawChars) if (ch != '.' && ch != '\n') letters++;
		if (letters != a.mAll.Count || sa.Length != 17 * 8) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
