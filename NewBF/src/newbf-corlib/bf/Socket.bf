// NewBF corlib — System.Net.Socket (N46), after upstream's Socket.bf
// (Copyright (c) 2019 BeefyTech LLC, MIT): TCP only. Left out of a program that
// names none of it. UDP, `Select`, `Poll`, `GetAddrInfo` and the options of a
// socket are not here.
static class SocketIO {
	[LinkName("newbf_socket_listen")] public static extern int64 Listen(uint8* ip, int32 ipLen, int32 port);
	[LinkName("newbf_socket_connect")] public static extern int64 Connect(char8* host, int32 len, int32 port, uint8* ip);
	[LinkName("newbf_socket_accept")] public static extern int64 Accept(int64 h, uint8* ip, int32* port);
	[LinkName("newbf_socket_blocking")] public static extern int32 Blocking(int64 h, int32 on);
	[LinkName("newbf_socket_recv")] public static extern int32 Recv(int64 h, void* buf, int32 cap, int32 peek);
	[LinkName("newbf_socket_send")] public static extern int32 Send(int64 h, void* buf, int32 len);
	[LinkName("newbf_socket_shutdown")] public static extern int32 Shutdown(int64 h, int32 how);
	[LinkName("newbf_socket_port")] public static extern int32 Port(int64 h);
	[LinkName("newbf_socket_free")] public static extern void Free(int64 h);
}

enum MessageFlags : int32 { None = 0, Peek = 0x2 }

class Socket {
	// (The same numbers on every system: upstream's POSIX ones.)
	public enum SocketError : int32 {
		Interrupted = 4,
		InvalidHandle = 9,
		PermissionDenied = 13,
		InvalidArgument = 22,
		TooManyOpenInSystem = 23,
		TooManyOpen = 24,
		WouldBlock = 11,
		InProgress = 115,
		AddressInUse = 98,
		AddressUnavailable = 99,
		NetworkDown = 100,
		NetworkUnreachable = 101,
		NetworkReset = 102,
		ConnectionAborted = 103,
		ConnectionReset = 104,
		NoBufferSpace = 105,
		AlreadyConnected = 106,
		NotConnected = 107,
		SocketShutdown = 108,
		TimedOut = 110,
		ConnectionRefused = 111,
		HostDown = 112,
		HostUnreachable = 113,
		ConnectionClosed = -1
	}

	[CRepr]
	public struct IPv4Address {
		public uint8 b1;
		public uint8 b2;
		public uint8 b3;
		public uint8 b4;
		public this(uint8 b1, uint8 b2, uint8 b3, uint8 b4) {
			this.b1 = b1;
			this.b2 = b2;
			this.b3 = b3;
			this.b4 = b4;
		}
	}

	public struct SockAddr_in {
		public uint16 sin_port;
		public IPv4Address sin_addr;
	}

	public enum ShutdownDirection : int32 { Recieve = 0, Send = 1, Both = 2 }

	int64 mHandle;
	bool mIsConnected;
	bool mIsBlocking = false;

	public ~this() { this.Close(); }

	public static int32 Init(uint16 versionRequired = 0x0202) { return 0; }
	public static int32 Uninit() { return 0; }

	public bool IsOpen { get { return this.mHandle != 0; } }
	public bool IsConnected { get { return this.mIsConnected; } }
	// Whether its calls wait; they do not unless this is set, as upstream.
	public bool Blocking {
		get { return this.mIsBlocking; }
		set {
			this.mIsBlocking = value;
			this.SayBlocking();
		}
	}
	// (Not upstream's.) The port at this side: which one `Listen(0)` took.
	public int32 LocalPort { get { return SocketIO.Port(this.mHandle); } }

	void SayBlocking() {
		int32 on = 0;
		if (this.mIsBlocking) { on = 1; }
		SocketIO.Blocking(this.mHandle, on);
	}
	Result<void, SocketError> Opened(int64 h) {
		if (h <= 0) { return .Err((SocketError)(int32)(0 - h)); }
		this.Close();
		this.mHandle = h;
		this.SayBlocking();
		return .Ok;
	}

	// (The system's own number of waiting callers.)
	public Result<void, SocketError> Listen(int32 port, int32 backlog = 5) {
		uint8[16] any = .();
		return this.Opened(SocketIO.Listen(&any[0], 16, port));
	}
	public Result<void, SocketError> ListenLocal(int32 port, int32 backlog = 5) { return this.Listen(IPv4Address(127, 0, 0, 1), port, backlog); }
	public Result<void, SocketError> Listen(IPv4Address address, int32 port, int32 backlog = 5) {
		IPv4Address at = address;
		return this.Opened(SocketIO.Listen((uint8*)&at, 4, port));
	}

	public Result<void, SocketError> Connect(StringView addr, int32 port) {
		SockAddr_in found = .();
		return this.Connect(addr, port, out found);
	}
	public Result<void, SocketError> Connect(StringView addr, int32 port, out SockAddr_in sockAddr) {
		SockAddr_in to = .();
		to.sin_port = (uint16)port;
		int64 h = SocketIO.Connect(addr.Ptr, (int32)addr.Length, port, (uint8*)&to.sin_addr);
		sockAddr = to;
		if (this.Opened(h) case .Err(let e)) { return .Err(e); }
		this.mIsConnected = true;
		return .Ok;
	}

	public Result<void, SocketError> AcceptFrom(Socket listenSocket) {
		SockAddr_in client = .();
		return this.AcceptFrom(listenSocket, out client);
	}
	public Result<void, SocketError> AcceptFrom(Socket listenSocket, out SockAddr_in clientAddr) {
		SockAddr_in from = .();
		int32 port = 0;
		int64 h = SocketIO.Accept(listenSocket.mHandle, (uint8*)&from.sin_addr, &port);
		from.sin_port = (uint16)port;
		clientAddr = from;
		if (this.Opened(h) case .Err(let e)) { return .Err(e); }
		this.mIsConnected = true;
		return .Ok;
	}

	SocketError Failed(int32 code) {
		SocketError e = (SocketError)(0 - code);
		if (e == .NetworkReset || e == .ConnectionAborted || e == .ConnectionReset) { this.mIsConnected = false; }
		return e;
	}
	// `.Err(.ConnectionClosed)` where the other side has ended.
	public Result<int, SocketError> Recv(void* ptr, int size, MessageFlags flags = .None) {
		int32 peek = 0;
		if (flags == .Peek) { peek = 1; }
		int32 n = SocketIO.Recv(this.mHandle, ptr, (int32)size, peek);
		if (n == 0) {
			this.mIsConnected = false;
			return .Err(.ConnectionClosed);
		}
		if (n < 0) { return .Err(this.Failed(n)); }
		return .Ok(n);
	}
	public Result<int, SocketError> Send(void* ptr, int size, MessageFlags flags = .None) {
		int32 n = SocketIO.Send(this.mHandle, ptr, (int32)size);
		if (n < 0) { return .Err(this.Failed(n)); }
		return .Ok(n);
	}
	public Result<void, SocketError> Shutdown(ShutdownDirection how = .Both) {
		int32 n = SocketIO.Shutdown(this.mHandle, (int32)how);
		if (n < 0) { return .Err((SocketError)(0 - n)); }
		this.mIsConnected = false;
		return .Ok;
	}
	public void Close() {
		this.mIsConnected = false;
		if (this.mHandle != 0) { SocketIO.Free(this.mHandle); }
		this.mHandle = 0;
	}
}
