// N39: `private` and `protected` from outside; a member that says nothing is
// private.
using System;

class Account {
	int mMoney = 5;
	private int mPin;
	protected int mKind;
	public int mOpen;
	static int sCount;
	void Count() { sCount++; }
	protected void Audit() { }
	protected virtual int Level() { return 1; }
	private this(int pin) { mPin = pin; }
	public this() { Count(); }
	public bool Same(Account o) { return mPin == o.mPin; }
	public class Peek { public int Look(Account a) { return a.mPin; } }
	enum Secret { A, B }
	private int Pin { get { return mPin; } set { mPin = value; } }
}
class Savings : Account {
	public this() : base(4) { } // refuse: private
	public void Use() {
		mKind = 3;
		Audit();
		this.mKind++;
		base.Audit();
		mPin = 3; // refuse: private
		Count(); // refuse: private
		Account a = this;
		a.mKind = 4; // refuse: protected
	}
	protected override int Level() { return base.Level() + 1; }
}
struct Size { int w; public int h; }
class Program {
	public static int32 Main() {
		let a = scope Account();
		a.mMoney = 3; // refuse: private
		int n = a.mPin; // refuse: private
		a.mKind = 2; // refuse: protected
		a.mOpen = 2;
		a.Count(); // refuse: private
		a.Audit(); // refuse: protected
		Account.sCount = 3; // refuse: private
		a.[Friend]mPin = 3;
		a.[Friend]Count();
		n = a.Pin; // refuse: private
		let b = scope Account(3); // refuse: private
		Size s = .();
		s.w = 2; // refuse: private
		s.h = 2;
		return 0;
	}
}
