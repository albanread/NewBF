// expect: 42
// N41: A* over a map read from text, with a generic priority queue, hashed points and a reversed path.
using System;
using System.Collections;

typealias Pt = (int x, int y);

class PriorityQueue<TItem, TKey> where TKey : IOpComparable
{
	List<(TItem item, TKey key)> mHeap = new .() ~ delete _;
	public bool IsEmpty => mHeap.Count == 0;

	public void Enqueue(TItem item, TKey key)
	{
		int i = mHeap.Count;
		mHeap.Add((item, key));
		while (i > 0)
		{
			int up = (i - 1) >> 1;
			if (mHeap[up].key <= mHeap[i].key) break;
			(mHeap[up], mHeap[i]) = (mHeap[i], mHeap[up]);
			i = up;
		}
	}

	public TItem Dequeue()
	{
		let top = mHeap[0].item;
		let last = mHeap.PopBack();
		if (mHeap.Count == 0) return top;
		mHeap[0] = last;
		int i = 0;
		repeat
		{
			int kid = i * 2 + 1;
			if (kid >= mHeap.Count) break;
			if (kid + 1 < mHeap.Count && mHeap[kid + 1].key < mHeap[kid].key) kid++;
			if (mHeap[i].key <= mHeap[kid].key) break;
			Swap!(mHeap[i], mHeap[kid]);
			i = kid;
		}
		while (true);
		return top;
	}
}

class Map
{
	char8[,] mCells ~ delete _;
	public Pt mStart, mEnd;

	public this(StringView text)
	{
		int wide = 0, high = 0;
		for (let line in text.Split('\n')) { wide = Math.Max(wide, line.Length); high++; }
		mCells = new char8[high, wide];
		for (let line in text.Split('\n'))
			for (let c in line.RawChars)
			{
				Pt p = (@c.Index, @line.MatchIndex);
				mCells[p.y, p.x] = c;
				switch (c)
				{
				case 'S': mStart = p;
				case 'E': mEnd = p;
				}
			}
	}

	int Cost(Pt p)
	{
		if (p.x < 0 || p.y < 0 || p.x >= mCells.GetLength(1) || p.y >= mCells.GetLength(0)) return -1;
		switch (mCells[p.y, p.x])
		{
		case '#': return -1;
		case '~': return 5;
		default: return 1;
		}
	}

	public int Find(String drawn)
	{
		Dictionary<int, int> best = scope .();
		Dictionary<int, Pt> from = scope .();
		PriorityQueue<Pt, int> open = scope .();
		int Key(Pt p) => p.y * 1000 + p.x;
		int Guess(Pt p) => Math.Abs(p.x - mEnd.x) + Math.Abs(p.y - mEnd.y);
		best[Key(mStart)] = 0;
		open.Enqueue(mStart, Guess(mStart));
		int total = -1;
		Search: while (!open.IsEmpty)
		{
			Pt p = open.Dequeue();
			int so = best[Key(p)];
			if (p == mEnd) { total = so; break Search; }
			for (let d in Pt[4]((1, 0), (0, 1), (-1, 0), (0, -1)))
			{
				Pt q = (p.x + d.x, p.y + d.y);
				int cost = Cost(q);
				if (cost < 0) continue;
				if (best.TryAdd(Key(q), let k, let v) || *v > so + cost)
				{
					*v = so + cost;
					from[Key(q)] = p;
					open.Enqueue(q, so + cost + Guess(q));
				}
			}
		}
		if (total < 0) return total;
		for (Pt p = from[Key(mEnd)]; p != mStart; p = from[Key(p)])
			mCells[p.y, p.x] = '*';
		for (int y < mCells.GetLength(0))
		{
			for (int x < mCells.GetLength(1)) drawn.Append(mCells[y, x]);
			drawn.Append('/');
		}
		return total;
	}
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		String o = scope .();
		Map m = scope .("""
			S.#....
			..#.##.
			...~..E
			.#.##..
			""");
		int n = m.Find(o);
		if (n != 12 || o != "S*#..../.*#.##./.*****E/.#.##../") { Console.WriteLine("{} {}", n, o); bad++; }
		Map shut = scope .("S.#\n.#E");
		if (shut.Find(o) != -1) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
