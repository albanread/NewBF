// NewBF corlib: System.Threading.ThreadPool and System.Threading.Tasks (N46),
// by the names of upstream's ThreadPool.bf, Tasks/Task.bf and Tasks/Future.bf
// (BeefLibs corlib, MIT, Copyright (c) 2019 BeefyTech LLC, with portions of
// code released by Microsoft under the MIT licence). The code is our own.
namespace System.Threading
{
	delegate void WorkDelegate();

	interface IThreadPoolWorkItem
	{
		void ExecuteWorkItem();
		void MarkAborted();
	}

	class ThreadPoolEntry
	{
		public WorkDelegate mCallback ~ delete _;
		public IThreadPoolWorkItem mItem;
	}

	/// At most four threads, made when there is work for them. What is queued
	/// when `Main` returns is done before the program ends.
	static class ThreadPool
	{
		const int cMaxThreads = 4;

		static Monitor sMonitor = new Monitor() ~ delete _;
		static WaitEvent sWake = new WaitEvent() ~ delete _;
		static List<Thread> sThreads = new List<Thread>() ~ delete _;
		static List<ThreadPoolEntry> sEntries = new List<ThreadPoolEntry>() ~ delete _;
		// Threads that wait for work.
		static int sIdle;
		static bool sShuttingDown;
		static int sMaxStackSize;

		public static int MaxStackSize
		{
			get { return sMaxStackSize; }
			set { sMaxStackSize = value; }
		}

		static ~this()
		{
			sMonitor.Enter();
			sShuttingDown = true;
			sMonitor.Exit();
			sWake.Set(true);
			// (One at work may still queue more, and that make another thread.)
			int i = 0;
			while (true)
			{
				sMonitor.Enter();
				Thread t = i < sThreads.Count ? sThreads[i] : null;
				sMonitor.Exit();
				if (t == null)
					break;
				t.Join();
				delete t;
				i++;
			}
		}

		static void Queue(ThreadPoolEntry entry)
		{
			sMonitor.Enter();
			sEntries.Add(entry);
			if (sEntries.Count > sIdle && sThreads.Count < cMaxThreads)
			{
				ThreadStart run = new => WorkerProc;
				Thread thread = new Thread(run, sMaxStackSize);
				String name = scope String();
				name.Append("ThreadPool Worker ");
				sThreads.Count.ToString(name);
				thread.SetName(name);
				// (The end of `Main` does not wait for it: `~this` does.)
				thread.IsBackground = true;
				sThreads.Add(thread);
				thread.Start(false);
			}
			sMonitor.Exit();
			sWake.Set(false);
		}

		/// The pool owns the delegate, and deletes it.
		public static bool QueueUserWorkItem(WorkDelegate waitCallback)
		{
			ThreadPoolEntry entry = new ThreadPoolEntry();
			entry.mCallback = waitCallback;
			Queue(entry);
			return true;
		}

		public static bool QueueUserWorkItem(IThreadPoolWorkItem workItem)
		{
			ThreadPoolEntry entry = new ThreadPoolEntry();
			entry.mItem = workItem;
			Queue(entry);
			return true;
		}

		/// Takes it out again, if no thread has begun it.
		public static bool TryPopCustomWorkItem(IThreadPoolWorkItem workItem)
		{
			ThreadPoolEntry found = null;
			Object item = (Object)workItem;
			sMonitor.Enter();
			for (int i = 0; i < sEntries.Count; i++)
			{
				Object other = (Object)sEntries[i].mItem;
				if (other != null && Internal.UnsafeCastToPtr(other) == Internal.UnsafeCastToPtr(item))
				{
					found = sEntries[i];
					sEntries.RemoveAt(i);
					break;
				}
			}
			sMonitor.Exit();
			if (found == null)
				return false;
			delete found;
			return true;
		}

		static void WorkerProc()
		{
			while (true)
			{
				ThreadPoolEntry entry = null;
				bool more = false;
				bool ends = false;
				sMonitor.Enter();
				if (sEntries.Count > 0)
				{
					entry = sEntries[0];
					sEntries.RemoveAt(0);
					more = sEntries.Count > 0;
				}
				else if (sShuttingDown)
					ends = true;
				else
					sIdle++;
				sMonitor.Exit();
				if (ends)
					return;
				if (entry == null)
				{
					sWake.WaitFor(-1);
					sMonitor.Enter();
					sIdle--;
					sMonitor.Exit();
					continue;
				}
				// (One `Set` may stand for two.)
				if (more)
					sWake.Set(false);
				if (entry.mItem != null)
				{
					IThreadPoolWorkItem item = entry.mItem;
					item.ExecuteWorkItem();
				}
				else
					entry.mCallback();
				delete entry;
			}
		}
	}

	static class Timeout
	{
		public const int Infinite = -1;
	}

	class CancellationTokenSource
	{
		bool mCanceled;

		public bool IsCancellationRequested { get { return mCanceled; } }
		/// (Upstream's has neither of these two yet.)
		public void Cancel() { mCanceled = true; }
		public CancellationToken Token { get { return CancellationToken(this); } }
	}

	struct CancellationToken
	{
		CancellationTokenSource mSource;

		public this(CancellationTokenSource source) { mSource = source; }

		public static CancellationToken None { get { return default(CancellationToken); } }
		public bool IsCancellationRequested
		{
			get
			{
				CancellationTokenSource s = mSource;
				return s != null && s.IsCancellationRequested;
			}
		}
		public bool CanBeCanceled { get { return mSource != null; } }
	}
}

namespace System.Threading.Tasks
{
	enum TaskCreationOptions
	{
		None = 0x0,
		PreferFairness = 0x01,
		LongRunning = 0x02,
		AttachedToParent = 0x04,
		DenyChildAttach = 0x08,
		HideScheduler = 0x10,
		RunContinuationsAsynchronously = 0x40
	}

	/// Something to be done on another thread. It owns its delegate. To delete
	/// one that was started waits for it.
	class Task : IThreadPoolWorkItem
	{
		// 0 made, 1 in the queue, 2 at work, 3 its value is there, 4 done
		protected int32 mPhase;
		protected bool mDetached;
		protected bool mCanceled;
		protected int mRunner;
		protected int32 mRefCount = 1;
		protected Monitor mMonitor = new Monitor() ~ delete _;
		protected WaitEvent mDone = new WaitEvent() ~ delete _;
		protected delegate void() mAction ~ delete _;
		protected delegate void(Object) mActionWith ~ delete _;
		protected Object mStateObject;
		protected CancellationToken mToken;

		protected this() { }

		public this(delegate void() action) { mAction = action; }
		public this(delegate void() action, CancellationToken cancellationToken)
		{
			mAction = action;
			mToken = cancellationToken;
		}
		public this(delegate void(Object) action, Object state, CancellationToken cancellationToken, TaskCreationOptions creationOptions)
		{
			mActionWith = action;
			mStateObject = state;
			mToken = cancellationToken;
		}

		public ~this() { Leave(); }

		/// Waits for the thread that is at it. A derived class does this first
		/// of all: its own fields go before the destructor above runs.
		protected void Leave()
		{
			if (Phase != 0 && mRunner != Thread.CurrentThreadId)
				WaitDone(-1);
		}

		protected int32 Phase
		{
			get
			{
				mMonitor.Enter();
				int32 phase = mPhase;
				mMonitor.Exit();
				return phase;
			}
		}

		public bool IsCompleted { get { return Phase >= 3; } }
		public bool IsCanceled { get { return IsCompleted && mCanceled; } }
		public Object AsyncState { get { return mStateObject; } }

		public void Start()
		{
			mMonitor.Enter();
			bool first = mPhase == 0;
			mPhase = 1;
			mMonitor.Exit();
			if (!first)
				Runtime.FatalError("The task was started before");
			IThreadPoolWorkItem item = this;
			ThreadPool.QueueUserWorkItem(item);
		}

		/// Runs it on this thread.
		public void RunSynchronously()
		{
			mMonitor.Enter();
			bool first = mPhase == 0;
			mPhase = 1;
			mMonitor.Exit();
			if (!first)
				Runtime.FatalError("The task was started before");
			ExecuteWorkItem();
		}

		protected virtual void Run()
		{
			if (mAction != null)
				mAction();
			else if (mActionWith != null)
				mActionWith(mStateObject);
		}

		protected virtual void Continue() { }

		public void MarkAborted() { }

		public void ExecuteWorkItem()
		{
			mMonitor.Enter();
			mPhase = 2;
			mRunner = Thread.CurrentThreadId;
			mMonitor.Exit();
			if (mToken.IsCancellationRequested)
				mCanceled = true;
			else
				Run();
			mMonitor.Enter();
			mPhase = 3;
			mMonitor.Exit();
			Continue();
			mMonitor.Enter();
			mPhase = 4;
			bool gone = mDetached;
			if (!gone)
				mRunner = 0;
			mMonitor.Exit();
			if (gone)
				delete this;
			else
				// (The last of it: whoever waits may delete the task at once.)
				mDone.Set(true);
		}

		protected bool WaitDone(int ms)
		{
			// (It would wait for itself.)
			if (mRunner == Thread.CurrentThreadId && Phase >= 3)
				return true;
			// One that no thread has begun is done here: all of the pool's may
			// be waiting as this one is.
			if (ms < 0 && Phase == 1)
			{
				IThreadPoolWorkItem item = this;
				if (ThreadPool.TryPopCustomWorkItem(item))
					ExecuteWorkItem();
			}
			return mDone.WaitFor(ms);
		}

		public void Wait() { WaitDone(-1); }
		public bool Wait(int millisecondsTimeout) { return WaitDone(millisecondsTimeout); }
		public bool Wait(int millisecondsTimeout, CancellationToken cancellationToken) { return WaitDone(millisecondsTimeout); }

		/// The task is deleted when it is done.
		public void Detach()
		{
			mMonitor.Enter();
			bool done = mPhase == 4;
			if (!done)
				mDetached = true;
			mMonitor.Exit();
			if (done)
				delete this;
		}

		public void Ref()
		{
			mMonitor.Enter();
			mRefCount++;
			mMonitor.Exit();
		}
		public void Deref()
		{
			mMonitor.Enter();
			mRefCount--;
			bool last = mRefCount == 0;
			// (From a continuation: when that is over.)
			bool later = last && mPhase == 3 && mRunner == Thread.CurrentThreadId;
			if (later)
				mDetached = true;
			mMonitor.Exit();
			if (last && !later)
				delete this;
		}
		public void Dispose() { Deref(); }
	}

	class Task<TResult> : Task
	{
		protected TResult mResult;
		delegate TResult(Object) mFunc ~ delete _;
		List<delegate void(Task<TResult>)> mContinuations = new List<delegate void(Task<TResult>)>() ~ delete _;

		protected this() { }
		public this(delegate TResult(Object) func, Object state, CancellationToken cancellationToken, TaskCreationOptions creationOptions)
		{
			mFunc = func;
			mStateObject = state;
			mToken = cancellationToken;
		}

		public ~this() { Leave(); }

		/// Waits for it.
		public TResult Result
		{
			get
			{
				WaitDone(-1);
				return mResult;
			}
		}

		protected override void Run()
		{
			if (mFunc != null)
				mResult = mFunc(mStateObject);
		}

		/// Calls it with the task when that has its value: on the task's thread,
		/// or where it has already, now. The caller owns the delegate.
		public Task ContinueWith(delegate void(Task<TResult>) continuationAction)
		{
			mMonitor.Enter();
			bool now = mPhase >= 3;
			if (!now)
				mContinuations.Add(continuationAction);
			mMonitor.Exit();
			if (now)
				continuationAction(this);
			return null;
		}

		protected override void Continue()
		{
			for (int i = 0; i < mContinuations.Count; i++)
			{
				delegate void(Task<TResult>) next = mContinuations[i];
				next(this);
			}
		}
	}
}
