// expect: 42
// N41: a small language: tokens, a tree of classes with virtual methods, scopes, closures over loops, and errors with places.
using System;
using System.Collections;

namespace Calc
{
	enum Op { Add, Sub, Mul, Div, Less, Equal }

	abstract class Node
	{
		public int mAt;
		public abstract Result<double, (int at, String why)> Eval(Scope s);
	}

	class Scope
	{
		public Scope mOuter;
		public Dictionary<String, double> mVars = new .() ~ DeleteDictionaryAndKeys!(_);
		public Dictionary<StringView, FunNode> mFuns = new .() ~ delete _;
		public this(Scope outer = null) { mOuter = outer; }
		public Scope Find(StringView name)
		{
			for (Scope s = this; s != null; s = s.mOuter)
				if (s.mVars.ContainsKeyAlt(name))
					return s;
			return null;
		}
		public void Set(StringView name, double v)
		{
			let s = Find(name) ?? this;
			if (s.mVars.TryAddAlt(name, let key, let value))
				*key = new String(name);
			*value = v;
		}
	}

	class Num : Node
	{
		double mV;
		public this(double v) { mV = v; }
		public override Result<double, (int at, String why)> Eval(Scope s) => mV;
	}

	class Var : Node
	{
		StringView mName;
		public this(StringView n) { mName = n; }
		public override Result<double, (int at, String why)> Eval(Scope s)
		{
			if (let f = s.Find(mName))
				return f.mVars[scope String(mName)];
			return .Err((mAt, "no such name"));
		}
	}

	class Bin : Node
	{
		Op mOp;
		Node mA ~ delete _;
		Node mB ~ delete _;
		public this(Op op, Node a, Node b) { mOp = op; mA = a; mB = b; }
		public override Result<double, (int at, String why)> Eval(Scope s)
		{
			double a = Try!(mA.Eval(s));
			double b = Try!(mB.Eval(s));
			switch (mOp)
			{
			case .Add: return a + b;
			case .Sub: return a - b;
			case .Mul: return a * b;
			case .Less: return a < b ? 1 : 0;
			case .Equal: return a == b ? 1 : 0;
			case .Div:
				if (b == 0)
					return .Err((mAt, "division by nothing"));
				return a / b;
			}
		}
	}

	class If : Node
	{
		Node[3] mParts ~ { for (let p in _) delete p; };
		public this(Node c, Node t, Node e) { mParts = .(c, t, e); }
		public override Result<double, (int at, String why)> Eval(Scope s) => mParts[Try!(mParts[0].Eval(s)) != 0 ? 1 : 2].Eval(s);
	}

	class FunNode
	{
		public List<StringView> mArgs = new .() ~ delete _;
		public Node mBody ~ delete _;
	}

	class Call : Node
	{
		StringView mName;
		List<Node> mArgs ~ DeleteContainerAndItems!(_);
		public this(StringView n, List<Node> args) { mName = n; mArgs = args; }
		public override Result<double, (int at, String why)> Eval(Scope s)
		{
			Scope top = s;
			while (top.mOuter != null)
				top = top.mOuter;
			if (!top.mFuns.TryGetValue(mName, let f))
				return .Err((mAt, "no such function"));
			if (f.mArgs.Count != mArgs.Count)
				return .Err((mAt, "wrong number of arguments"));
			Scope inner = scope .(top);
			for (let a in mArgs)
				inner.mVars[new String(f.mArgs[@a.Index])] = Try!(a.Eval(s));
			return f.mBody.Eval(inner);
		}
	}

	class Reader
	{
		StringView mText;
		int mAt;
		public this(StringView t) { mText = t; }
		char8 Cur { get { while (mAt < mText.Length && mText[mAt] == ' ') mAt++; return mAt < mText.Length ? mText[mAt] : '\0'; } }
		bool Eat(char8 c) { if (Cur != c) return false; mAt++; return true; }
		StringView Word()
		{
			char8 c = Cur;
			int from = mAt;
			if (c.IsLetter)
				while (mAt < mText.Length && mText[mAt].IsLetterOrDigit)
					mAt++;
			return mText[from..<mAt];
		}
		public Node Sum()
		{
			Node a = Product();
			while (true)
			{
				int at = mAt;
				Op op;
				if (Eat('+')) op = .Add;
				else if (Eat('-')) op = .Sub;
				else if (Eat('<')) op = .Less;
				else if (Eat('=')) op = .Equal;
				else return a;
				a = new Bin(op, a, Product()) { mAt = at };
			}
		}
		Node Product()
		{
			Node a = Atom();
			while (Cur == '*' || Cur == '/')
			{
				int at = mAt;
				a = new Bin(mText[mAt++] == '*' ? .Mul : .Div, a, Atom()) { mAt = at };
			}
			return a;
		}
		Node Atom()
		{
			if (Eat('('))
			{
				Node n = Sum();
				Eat(')');
				if (Eat('?'))
				{
					Node t = Sum();
					Eat(':');
					return new If(n, t, Sum());
				}
				return n;
			}
			char8 c = Cur;
			int at = mAt;
			if (c.IsDigit)
			{
				while (mAt < mText.Length && (mText[mAt].IsDigit || mText[mAt] == '.'))
					mAt++;
				return new Num(double.Parse(mText[at..<mAt]).Value);
			}
			StringView w = Word();
			if (Eat('('))
			{
				List<Node> args = new .();
				while (!Eat(')'))
				{
					args.Add(Sum());
					Eat(',');
				}
				return new Call(w, args) { mAt = at };
			}
			return new Var(w) { mAt = at };
		}
		public FunNode Fun(out StringView name)
		{
			FunNode f = new .();
			name = Word();
			Eat('(');
			while (!Eat(')'))
			{
				f.mArgs.Add(Word());
				Eat(',');
			}
			Eat(':');
			f.mBody = Sum();
			return f;
		}
	}

	class Program
	{
		static void Run(Scope s, StringView line, String o)
		{
			if (line.StartsWith("def "))
			{
				let f = scope Reader(line.Substring(4)).Fun(let name);
				s.mFuns[name] = f;
				return;
			}
			Node n = scope Reader(line).Sum();
			defer delete n;
			switch (n.Eval(s))
			{
			case .Ok(let v): s.Set("it", v); o.AppendF("{};", v);
			case .Err((let at, let why)): o.AppendF("{} at {};", why, at);
			}
		}

		public static int32 Main()
		{
			Scope s = scope .();
			defer { for (let f in s.mFuns.Values) delete f; }
			s.Set("x", 10);
			String o = scope .();
			String text = """
				1 + 2 * 3
				(x - 4) / 4
				it * 2
				def fact(n): (n < 2) ? 1 : n * fact(n - 1)
				fact(10)
				def fib(n): (n < 2) ? n : fib(n - 1) + fib(n - 2)
				fib(15)
				1 + y
				5 / (x - 10)
				fact(1, 2)
				nope(3)
				""";
			for (let line in text.Split('\n'))
				Run(s, line, o);
			if (o == "7;1.5;3;3628800;610;no such name at 4;division by nothing at 2;wrong number of arguments at 0;no such function at 0;")
				return 42;
			Console.WriteLine(o);
			return 1;
		}
	}
}
