// expect: 42
// N41: tasks with dependencies: ordered by a topological sort, run against a clock, cycles reported.
using System;
using System.Collections;

class Task
{
	public String mName ~ delete _;
	public int mTime;
	public List<Task> mNeeds = new .() ~ delete _;
	public int mStart = -1;
	public int End => mStart + mTime;
	public delegate void(Task) mDone ~ delete _;
	public this(StringView name, int time, delegate void(Task) done = null)
	{
		mName = new .(name);
		mTime = time;
		mDone = done;
	}
}

class Plan
{
	enum Mark { New, Open, Done }
	append List<Task> mTasks ~ ClearAndDeleteItems!(_);
	public Task Add(StringView name, int time, params StringView[] needs)
	{
		Task t = new .(name, time);
		for (let n in needs)
		{
			int at = mTasks.FindIndex(scope (o) => o.mName == n);
			Runtime.Assert(at >= 0, "a need is not there");
			t.mNeeds.Add(mTasks[at]);
		}
		return mTasks.Add(.. t);
	}

	public Result<void> Order(List<Task> into, String cycle = null)
	{
		Dictionary<Task, Mark> marks = scope .();
		bool Visit(Task t)
		{
			marks.TryGetValue(t, let m);
			if (m == .Done) return true;
			if (m == .Open) { cycle?.AppendF("{}", t.mName); return false; }
			marks[t] = .Open;
			for (let n in t.mNeeds)
				if (!Visit(n)) { cycle?.AppendF("<{}", t.mName); return false; }
			marks[t] = .Done;
			into.Add(t);
			return true;
		}
		for (let t in mTasks)
			if (!Visit(t)) return .Err;
		return .Ok;
	}

	public int Run(int machines, String log)
	{
		List<Task> order = scope .();
		if (Order(order) case .Err) return -1;
		int[] free = scope int[machines];
		for (let t in order)
		{
			int ready = 0;
			for (let n in t.mNeeds) ready = Math.Max(ready, n.End);
			int best = 0;
			for (int i in 1..<machines) if (free[i] < free[best]) best = i;
			t.mStart = Math.Max(ready, free[best]);
			free[best] = t.End;
			log.AppendF("{}@{}/{} ", t.mName, t.mStart, best);
			t.mDone?.Invoke(t);
		}
		int end = 0;
		for (let f in free) end = Math.Max(end, f);
		return end;
	}
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		Plan p = scope .();
		Task dig = p.Add("dig", 3);
		p.Add("buy", 2);
		p.Add("base", 4, "dig", "buy");
		p.Add("walls", 5, "base");
		p.Add("paint", 1, "buy");
		Task roof = p.Add("roof", 2, "walls");
		int told = 0;
		roof.mDone = new [&told](t) => { told = t.End; };
		String log = scope .();
		int end = p.Run(2, log);
		if (end != 14 || told != 14 || log != "dig@0/0 buy@0/1 base@3/1 walls@7/0 paint@7/1 roof@12/1 ") { Console.WriteLine("{} {}", end, log); bad++; }
		dig.mNeeds.Add(roof);
		String cycle = scope .();
		if (p.Order(scope .(), cycle) case .Ok) bad++;
		if (cycle != "dig<base<walls<roof<dig") { Console.WriteLine(cycle); bad++; }
		return bad == 0 ? 42 : (.)bad;
	}
}
