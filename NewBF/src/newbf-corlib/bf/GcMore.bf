// NewBF corlib: the rest of upstream's System.GC (N47), as it is there for a
// program without a collector (GC.bf, MIT, Copyright (c) 2019 BeefyTech LLC):
// NewBF has none, and these do nothing. Left out of a program that names none.
extension GC {
	public static void Report() { }
	public static void Shutdown() { }
	public static void Disable() { }
	public static void Start() { }
	public static void DebugDumpLeaks() { }
	public static void Mark(Object obj) { }
	public static void Mark(void* ptr, int size) { }
	public static void SetMaxRawDeferredObjectFreePercentage(int maxPercentage) { }
	public static void SetReleaseThreshold(uint64 allowedWasteBytes, float allowedWastePercentage, float maxPressure) { }
	public static void SetReleaseCheckPeriod(int periodMS) { }
	public static void SetAutoCollectPeriod(int periodMS) { }
	public static void SetCollectFreeThreshold(int freeBytes) { }
	public static void SetMaxPausePercentage(int maxPausePercentage) { }
	public static void ExcludeThreadId(int threadId) { }
}

// (What a class marks for the collector: nobody asks.)
extension Object
{
	protected virtual void GCMarkMembers() { }
}
