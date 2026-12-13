// expect: 42
// N41: many threads make, pass on and delete objects at once: the memory
// guard, the number texts and the files are shared by them all.
using System;
using System.Collections;
using System.IO;
using System.Threading;

class Node
{
	public int mValue;
	public Node mNext;
	public String mText ~ delete _;
	public this(int v, Node next) { mValue = v; mNext = next; mText = new $"n{v}"; }
}

class Stack
{
	Node mTop;

	// No lock: the top is exchanged by comparing.
	public void Push(Node n)
	{
		while (true)
		{
			Node top = Interlocked.Load(ref mTop);
			n.mNext = top;
			if (Interlocked.CompareExchange(ref mTop, top, n) == top)
				return;
		}
	}

	public Node TakeAll() { return Interlocked.Exchange(ref mTop, null); }
}

class Program
{
	const int cThreads = 6;
	const int cRounds = 150;
	static int32 sBad;
	static int sSum;

	static void Build(int id, Stack stack)
	{
		Random rand = scope Random(id + 1);
		List<String> words = scope .();
		Dictionary<int, String> seen = scope .();
		for (int i < cRounds)
		{
			String s = new String();
			s.AppendF("{}:{}:{:0.00}", id, i, (double)i / 4);
			words.Add(s);
			seen[i] = s;
			if (rand.Next(3) == 0)
			{
				String big = scope String();
				big.Append('x', rand.Next(5000));
				if (big.Length > 0 && big[big.Length - 1] != 'x')
					Interlocked.Increment(ref sBad);
			}
			stack.Push(new Node(id * 1000 + i, null));
		}
		for (int i < cRounds)
		{
			String want = scope $"{id}:{i}:{(double)i / 4:0.00}";
			if (words[i] != want || seen[i] != words[i])
				Interlocked.Increment(ref sBad);
		}
		for (String w in words)
			delete w;

		// A file of its own.
		String path = scope String();
		Path.GetTempPath(path);
		path.AppendF("newbf-threads-{}-{}.txt", Environment.GetProcessId(), id);
		String text = scope String();
		for (int i < 200)
			text.AppendF("{} ", id);
		String back = scope String();
		if (File.WriteAllText(path, text) case .Err || File.ReadAllText(path, back) case .Err || back != text)
			Interlocked.Increment(ref sBad);
		File.Delete(path).IgnoreError();
	}

	public static int32 Main()
	{
		Stack stack = scope .();
		List<Thread> threads = scope .();
		for (int id < cThreads)
			threads.Add(new Thread(new () => { Build(id, stack); }));
		for (var t in threads)
			t.Start(false);
		// This thread takes what they make while they make it.
		int count = 0;
		while (count < cThreads * cRounds)
		{
			Node n = stack.TakeAll();
			if (n == null)
				Thread.Sleep(1);
			while (n != null)
			{
				String want = scope $"n{n.mValue}";
				if (n.mText != want)
					sBad++;
				sSum += n.mValue;
				Node next = n.mNext;
				delete n;
				n = next;
				count++;
			}
		}
		for (var t in threads)
		{
			t.Join();
			delete t;
		}
		int want = 0;
		for (int id < cThreads)
			for (int i < cRounds)
				want += id * 1000 + i;
		return sBad == 0 && sSum == want && stack.TakeAll() == null ? 42 : 1;
	}
}
