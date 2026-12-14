// NewBF corlib — `Stopwatch.Elapsed` (N43), as upstream's. Left out of a
// program that does not name it.
extension Stopwatch {
	public TimeSpan Elapsed { get { return TimeSpan(ElapsedMicroseconds * 10); } }
}
