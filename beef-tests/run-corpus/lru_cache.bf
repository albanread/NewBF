// expect: 42
// N41: a least-recently-used cache on an intrusive list, with an interface for what it drops, disposing and generic constraints.
using System;
using System.Collections;

interface IWatcher<K, V> { void Dropped(K key, V value); }

class Lru<K, V> : IDisposable where K : IHashable where V : class, delete
{
	class Link
	{
		public Link mPrev, mNext;
		public K mKey;
		public V mValue;
		public void Cut() { mPrev.mNext = mNext; mNext.mPrev = mPrev; }
		public void After(Link l) { mPrev = l; mNext = l.mNext; l.mNext.mPrev = this; l.mNext = this; }
	}
	Link mHead = new .() ~ delete _;
	Dictionary<K, Link> mAt = new .() ~ delete _;
	int mMost;
	public IWatcher<K, V> Watcher { set; private get; }
	public int Hits { get; private set; }
	public int Misses { get; private set; }

	public this(int most)
	{
		mMost = most;
		mHead.mPrev = mHead.mNext = mHead;
	}
	public ~this() { Dispose(); }

	public void Dispose()
	{
		while (mHead.mNext != mHead) Drop(mHead.mNext);
	}

	void Drop(Link l)
	{
		l.Cut();
		mAt.Remove(l.mKey);
		Watcher?.Dropped(l.mKey, l.mValue);
		delete l.mValue;
		delete l;
	}

	public V Get(K key, delegate V(K) make)
	{
		if (mAt.TryGetValue(key, var l))
		{
			Hits++;
			l.Cut();
			l.After(mHead);
			return l.mValue;
		}
		Misses++;
		if (mAt.Count == mMost) Drop(mHead.mPrev);
		l = new Link() { mKey = key, mValue = make(key) };
		l.After(mHead);
		mAt[key] = l;
		return l.mValue;
	}

	public void Keys(List<K> into)
	{
		for (Link l = mHead.mNext; l != mHead; l = l.mNext) into.Add(l.mKey);
	}
}

class Watch : IWatcher<int, String>
{
	public String mLog = new .() ~ delete _;
	public void Dropped(int key, String value) { mLog.AppendF("{}={} ", key, value); }
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		Watch w = scope .();
		{
			using (Lru<int, String> cache = new .(3))
			{
				defer:: delete cache;
				cache.Watcher = w;
				for (int k in int[?](1, 2, 3, 1, 4, 2, 1))
				{
					String s = cache.Get(k, scope (k) => new String()..AppendF("n{}", k * k));
					if (s.Length < 2) bad++;
				}
				if (cache.Hits != 2 || cache.Misses != 5) { Console.WriteLine("{} {}", cache.Hits, cache.Misses); bad++; }
				List<int> keys = scope .();
				cache.Keys(keys);
				if (keys.Count != 3 || keys[0] != 1 || keys[1] != 2 || keys[2] != 4) bad++;
			}
		}
		if (w.mLog != "2=n4 3=n9 1=n1 2=n4 4=n16 ") { Console.WriteLine(w.mLog); bad++; }
		return bad == 0 ? 42 : (.)bad;
	}
}
