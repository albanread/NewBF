// expect: 42
// N46: System.Net.Socket over TCP, on 127.0.0.1 only: four callers at once,
// one end shut while the other is read, and the errors.
using System;
using System.Net;
using System.Threading;

// What the program says, to be looked at when it is done.
static class Out {
	static String sText = new .() ~ delete _;
	public static void Put<T>(T v) { sText.AppendF("{}", v); }
	public static void Line<T>(T v) { sText.AppendF("{}\n", v); }
	public static void End() { sText.Append('\n'); }
	public static void PutF(StringView f, params Object[] args) { sText.AppendF(f, params args); }
	public static void LineF(StringView f, params Object[] args) { sText.AppendF(f, params args); sText.Append('\n'); }
	public static bool Is(StringView want) {
		if (sText == want) { return true; }
		Console.WriteLine("got:\n{}", sText);
		return false;
	}
}

class Program {
	static int32 sServed;
	static int SendAll(Socket s, StringView t) {
		int at = 0;
		while (at < t.Length) {
			switch (s.Send(t.Ptr + at, t.Length - at)) {
			case .Ok(let n): at += n;
			case .Err: return -1;
			}
		}
		return at;
	}
	// Says everything back in capitals.
	static void Serve(Socket s) {
		char8[1000] buf = ?;
		while (true) {
			switch (s.Recv(&buf, 1000)) {
			case .Ok(let n):
				for (int i < n) buf[i] = buf[i].ToUpper;
				if (SendAll(s, .(&buf, n)) != n) return;
			case .Err(let e):
				if (e == .ConnectionClosed) Interlocked.Increment(ref sServed);
				return;
			}
		}
	}
	static int32 Main() {
		Socket.Init();
		Socket l = scope .();
		Out.Line(l.ListenLocal(0) case .Ok);
		int32 port = l.LocalPort;
		Out.LineF("{} {} {}", port > 0, l.IsOpen, l.IsConnected);
		// Nobody calls, and it does not wait.
		Socket none = scope .();
		if (none.AcceptFrom(l) case .Err(let e)) Out.Line(e);
		Out.Line(none.IsOpen);
		Socket twice = scope .();
		if (twice.ListenLocal(port) case .Err(let e)) Out.Line(e);
		l.Blocking = true;
		Thread server = scope .(new [&]() => {
			List<Thread> all = scope .();
			for (int i < 4) {
				Socket s = new .();
				s.Blocking = true;
				Socket.SockAddr_in from;
				s.AcceptFrom(l, out from).IgnoreError();
				if (from.sin_addr.b1 != 127 || from.sin_addr.b4 != 1 || from.sin_port == 0) Out.Line("from?");
				Thread t = new Thread(new () => { Serve(s); delete s; });
				all.Add(t);
				t.Start(false);
			}
			for (let t in all) { t.Join(); delete t; }
		});
		server.Start(false);
		Thread[4] cs = .();
		int32 right = 0;
		for (int k < 4) {
			cs[k] = new Thread(new [&right, =k, =port]() => {
				Socket c = scope .();
				c.Blocking = true;
				Socket.SockAddr_in at;
				if (c.Connect("127.0.0.1", port, out at) case .Err(let e)) { Out.Line(e); return; }
				if (at.sin_addr.b1 != 127 || !c.IsConnected) Out.Line("at?");
				String text = scope .();
				for (int i < 3000) text.AppendF("line {} of {};", i, k);
				Thread w = scope .(new [&]() => { SendAll(c, text); c.Shutdown(.Send).IgnoreError(); });
				w.Start(false);
				String back = scope .();
				char8[4096] buf = ?;
				while (c.Recv(&buf, 4096) case .Ok(let n)) back.Append(StringView(&buf, n));
				w.Join();
				text.ToUpper();
				if (back == text && !c.IsConnected) Interlocked.Increment(ref right);
			});
			cs[k].Start(false);
		}
		for (let t in cs) { t.Join(); delete t; }
		server.Join();
		Out.LineF("{} {}", right, sServed);
		l.Close();
		Out.Line(l.IsOpen);
		// Nobody is there any more.
		Socket late = scope .();
		if (late.Connect("127.0.0.1", port) case .Err(let e)) Out.Line(e);
		char8 one = 'x';
		if (late.Send(&one, 1) case .Err(let e)) Out.Line(e);
		Socket.Uninit();
		return Out.Is(
		"True\n" +
		"True True False\n" +
		"WouldBlock\n" +
		"False\n" +
		"AddressInUse\n" +
		"4 4\n" +
		"False\n" +
		"ConnectionRefused\n" +
		"InvalidHandle\n") ? 42 : 1;
	}
}
