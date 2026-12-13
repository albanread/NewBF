// NewBF corlib — System.Threading: Thread, Monitor and WaitEvent (N41).
//
// Ported from Beef's corlib (Threading/Thread.bf, Monitor.bf and Event.bf).
// Copyright (c) 2019 BeefyTech LLC — MIT License (see beef-tests/UPSTREAM-LICENSE.txt).
// Their native halves are newbf-runtime's threads.rs. Left out of a program
// that names none of them.
namespace System.Threading
{
	delegate void ThreadStart();
	delegate void ParameterizedThreadStart(Object obj);

	enum ThreadPriority
	{
		Lowest,
		BelowNormal,
		Normal,
		AboveNormal,
		Highest
	}

	sealed class Thread
	{
		[LinkName("newbf_sleep_ms")] static extern void SleepMs(int32 ms);
		[LinkName("newbf_thread_new")] static extern int64 NewNative();
		[LinkName("newbf_thread_run")] static extern int32 RunNative(int64 h, void* proc, void* arg, int64 stack);
		[LinkName("newbf_thread_join")] static extern int32 JoinNative(int64 h, int32 ms);
		[LinkName("newbf_thread_alive")] static extern int32 AliveNative(int64 h);
		[LinkName("newbf_thread_id")] static extern int64 IdNative(int64 h);
		[LinkName("newbf_thread_background")] static extern void BackgroundNative(int64 h, int32 background);
		[LinkName("newbf_thread_release")] static extern void ReleaseNative(int64 h);
		[LinkName("newbf_thread_yield")] static extern void YieldNative();

		// The object of the running thread. The main thread's is made when it
		// is first asked for, and is deleted with the statics.
		[ThreadStatic]
		static Thread sCurrent;
		static Thread sMain ~ delete _;

		// The runtime's handle; 0 for the main thread.
		int64 mHandle;
		int32 mMaxStackSize;
		ThreadStart mStart ~ delete _;
		ParameterizedThreadStart mStartWith ~ delete _;
		Object mStartArg;
		String mName ~ delete _;
		ThreadPriority mPriority = .Normal;
		bool mAutoDelete = true;
		bool mJoinOnDelete;
		bool mIsBackground;

		private this()
		{
			mAutoDelete = false;
		}

		/// The thread owns the delegate, and deletes it.
		public this(ThreadStart start) : this(start, 0)
		{
		}

		public this(ThreadStart start, int maxStackSize)
		{
			if (start == null || maxStackSize < 0)
				Runtime.FatalError("A thread needs something to run, and a stack size that is not negative");
			mStart = start;
			mMaxStackSize = (int32)maxStackSize;
			mHandle = NewNative();
		}

		public this(ParameterizedThreadStart start) : this(start, 0)
		{
		}

		public this(ParameterizedThreadStart start, int32 maxStackSize)
		{
			if (start == null || maxStackSize < 0)
				Runtime.FatalError("A thread needs something to run, and a stack size that is not negative");
			mStartWith = start;
			mMaxStackSize = maxStackSize;
			mHandle = NewNative();
		}

		public ~this()
		{
			if (mJoinOnDelete)
				Join();
			// One that deletes itself is not to be deleted by hand as well.
			if (mAutoDelete && sCurrent != this)
				Runtime.FatalError("A thread with AutoDelete set is deleted only by itself: Start(false) clears it");
			ReleaseNative(mHandle);
		}

		// What the runtime calls on the new thread; `target` is null.
		static void ThreadMain(void* arg)
		{
			Thread thread = (Thread)Internal.UnsafeCastToObject(arg);
			sCurrent = thread;
			if (thread.mStart != null)
				thread.mStart();
			else
				thread.mStartWith(thread.mStartArg);
			if (thread.mAutoDelete)
				delete thread;
		}

		void StartInternal()
		{
			function void(void*) proc = => ThreadMain;
			// No field is touched once it runs: it may be gone already.
			int32 started = RunNative(mHandle, (void*)proc, Internal.UnsafeCastToPtr(this), mMaxStackSize);
			if (started < 0)
				Runtime.FatalError("A thread can't be started while the compiler runs");
			if (started == 0)
				Runtime.FatalError("The thread was started before, or the system has no thread to give");
		}

		public void Start()
		{
			if (mStart == null)
				mStartArg = null;
			StartInternal();
		}

		public void Start(bool autoDelete)
		{
			mAutoDelete = autoDelete;
			Start();
		}

		public void Start(Object parameter)
		{
			if (mStart != null)
				Runtime.FatalError("The thread's delegate takes no parameter");
			mStartArg = parameter;
			StartInternal();
		}

		public void Start(Object parameter, bool autoDelete)
		{
			mAutoDelete = autoDelete;
			Start(parameter);
		}

		/// Waits for the thread to be done. One that is done stays so: it may
		/// be joined again, and by several threads at once.
		public void Join()
		{
			Join(-1);
		}

		/// The same, at most so many milliseconds (-1: for ever). Gives
		/// whether the thread is done.
		public bool Join(int millisecondsTimeout)
		{
			return mHandle == 0 || JoinNative(mHandle, (int32)millisecondsTimeout) != 0;
		}

		public bool IsAlive { get { return mHandle == 0 || AliveNative(mHandle) != 0; } }

		/// Whether the thread deletes its object when it is done.
		public bool AutoDelete
		{
			get { return mAutoDelete; }
			set
			{
				if (sCurrent != this && IsAlive)
					Runtime.FatalError("AutoDelete can't be changed from another thread while the thread runs");
				mAutoDelete = value;
			}
		}

		/// Whether the program may end while the thread runs.
		public bool IsBackground
		{
			get { return mIsBackground; }
			set
			{
				mIsBackground = value;
				if (mHandle != 0)
					BackgroundNative(mHandle, value ? 1 : 0);
			}
		}

		/// Kept for the program; the system's scheduler is not told.
		public ThreadPriority Priority
		{
			get { return mPriority; }
			set { mPriority = value; }
		}

		public void SetJoinOnDelete(bool joinOnDelete)
		{
			mJoinOnDelete = joinOnDelete;
		}

		public void SetName(String name)
		{
			delete mName;
			mName = name == null ? null : new String(name);
		}

		public void GetName(String outName)
		{
			if (mName != null)
				outName.Append(mName);
		}

		public int Id { get { return mHandle == 0 ? 1 : (int)IdNative(mHandle); } }

		public static int CurrentThreadId { get { return CurrentThread.Id; } }

		public static Thread CurrentThread
		{
			get
			{
				if (sCurrent == null)
				{
					sMain = new Thread();
					sCurrent = sMain;
				}
				return sCurrent;
			}
		}

		public static void Sleep(int32 millisecondsTimeout)
		{
			SleepMs(millisecondsTimeout);
		}

		public static void SpinWait(int iterations)
		{
			for (int i < iterations)
				YieldNative();
		}

		public static bool Yield()
		{
			YieldNative();
			return true;
		}
	}

	/// A lock that the thread that holds it may take again.
	class Monitor
	{
		[LinkName("newbf_monitor_new")] static extern int64 NewNative();
		[LinkName("newbf_monitor_enter")] static extern int32 EnterNative(int64 h, int32 ms);
		[LinkName("newbf_monitor_exit")] static extern int32 ExitNative(int64 h);
		[LinkName("newbf_monitor_release")] static extern void ReleaseNative(int64 h);

		public struct MonitorLockInstance : IDisposable
		{
			public Monitor mMonitor;
			public void Dispose()
			{
				mMonitor.Exit();
			}
		}

		int64 mHandle;

		public this()
		{
			mHandle = NewNative();
		}

		public ~this()
		{
			ReleaseNative(mHandle);
		}

		/// Acquires the lock. Will block if another thread holds it.
		///
		/// Multiple calls to Enter can be issued, and an equivalent number of
		/// Exits must be issued to allow another thread to enter.
		public MonitorLockInstance Enter()
		{
			MonitorLockInstance instance;
			instance.mMonitor = this;
			EnterNative(mHandle, -1);
			return instance;
		}

		public void Exit()
		{
			if (ExitNative(mHandle) == 0)
				Runtime.FatalError("A monitor can be exited only by the thread that is in it");
		}

		/// Attempt to enter without waiting. Gives whether it was entered.
		public bool TryEnter()
		{
			return EnterNative(mHandle, 0) != 0;
		}

		/// Blocks up to a timeout; with -1, for ever.
		public bool TryEnter(int millisecondsTimeout)
		{
			return EnterNative(mHandle, (int32)millisecondsTimeout) != 0;
		}
	}

	/// Something that threads wait for. `Set` lets one waiter through, now or
	/// when it comes; `Set(true)` lets all through until `Reset`.
	class WaitEvent
	{
		[LinkName("newbf_event_new")] static extern int64 NewNative(int32 isSet);
		[LinkName("newbf_event_set")] static extern void SetNative(int64 h, int32 stays);
		[LinkName("newbf_event_reset")] static extern void ResetNative(int64 h);
		[LinkName("newbf_event_wait")] static extern int32 WaitNative(int64 h, int32 ms);
		[LinkName("newbf_event_release")] static extern void ReleaseNative(int64 h);

		int64 mHandle;

		public this(bool initiallySet = false)
		{
			mHandle = NewNative(initiallySet ? 1 : 0);
		}

		public ~this()
		{
			ReleaseNative(mHandle);
		}

		public void Set(bool requireManualReset = false)
		{
			SetNative(mHandle, requireManualReset ? 1 : 0);
		}

		public void Reset()
		{
			ResetNative(mHandle);
		}

		public bool WaitFor(int waitMS = -1)
		{
			return WaitNative(mHandle, (int32)waitMS) != 0;
		}
	}
}
