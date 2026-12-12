// expect: 0
// N35: static events and delegates, `.Empty`, `EventArgs.Empty`.
using System;
using System.Collections;
class Program {
	static Event<EventHandler> sEvt;
	static event Action sE2;
	static Event<Action> sE3 ~ _.Dispose();
	static Action sNull;
	public static int32 Main() {
		int k = 5;
		sEvt.Add(new [&] (s, e) => { k += 1; });
		sEvt(null, .Empty);
		sEvt(null, EventArgs.Empty);
		sEvt.Dispose();
		sE2 += scope [&] () => { k += 10; };
		sE2();
		sE3.Add(new [&] () => { k += 100; });
		Program.sE3();
		if (sNull == null) { k += 1000; }
		return (.)(k - 1117);
	}
}
