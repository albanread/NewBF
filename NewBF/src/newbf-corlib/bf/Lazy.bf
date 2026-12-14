// NewBF corlib: System.Lazy<T> (N44), ported from upstream Beef (BeefLibs, MIT,
// Copyright (c) 2019 BeefyTech LLC). Upstream's takes a delegate that makes the
// value and does not call it; this one does.
using System.Threading;

enum LazyThreadMode { None, Lock, Lockless }

class Lazy<T> {
	Monitor mMonitor = new Monitor() ~ delete _;
	LazyThreadMode mThreadMode;
	bool mMade;
	T mValue;
	delegate T() mCreateDlg ~ delete _;
	delegate void(T value) mReleaseDlg ~ delete _;

	public this() { }
	public this(LazyThreadMode threadMode) { mThreadMode = threadMode; }
	public this(LazyThreadMode threadMode, delegate T() createDlg, delegate void(T value) releaseDlg = null) {
		mThreadMode = threadMode;
		mCreateDlg = createDlg;
		mReleaseDlg = releaseDlg;
	}
	public this(delegate void(T value) releaseDlg) { mReleaseDlg = releaseDlg; }
	public ~this() { if (mMade) { ReleaseValue(mValue); } }

	protected T DefaultCreateValue() { return default; }
	protected T DefaultCreateValue() where T : struct, new { return T(); }
	protected T DefaultCreateValue() where T : class {
		Runtime.FatalError("No create delegate specified and no public default constructor is available");
	}
	protected T DefaultCreateValue() where T : class, new { return new T(); }
	protected virtual T CreateValue() { return mCreateDlg != null ? mCreateDlg() : DefaultCreateValue(); }

	protected void DefaultReleaseValue(T val) { }
	protected void DefaultReleaseValue(T val) where T : struct, IDisposable { var val; val.Dispose(); }
	protected void DefaultReleaseValue(T val) where T : class { delete (Object)val; }
	protected virtual void ReleaseValue(T val) {
		if (mReleaseDlg != null) { mReleaseDlg(val); } else { DefaultReleaseValue(val); }
	}

	public ref T Value {
		get {
			if (mThreadMode == .None) {
				if (!mMade) { mValue = CreateValue(); mMade = true; }
			} else {
				mMonitor.Enter();
				if (!mMade) { mValue = CreateValue(); mMade = true; }
				mMonitor.Exit();
			}
			return ref mValue;
		}
	}
	public bool IsValueCreated { get { return mMade; } }
	public override void ToString(String strBuffer) {
		if (mMade) { strBuffer.AppendF("Value: {}", mValue); } else { strBuffer.Append("No Value"); }
	}
}
