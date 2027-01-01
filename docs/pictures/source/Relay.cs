// Stands between the window and its engine while `night` is filmed. A stage and a score take hours to move, so film-blood.py fills in theirs.
// It sends one JSON line for each state: {"plan": [...], "stages": [...], "score": {...}}.
//   csc -target:winexe -r:System.Web.Extensions.dll Relay.cs
using System; using System.Collections.Generic; using System.Diagnostics; using System.IO; using System.Net.Sockets; using System.Text; using System.Threading; using System.Web.Script.Serialization;
using Map = System.Collections.Generic.Dictionary<string, object>;
static class Relay {
  static readonly Stream Out = Console.OpenStandardOutput();
  static readonly Map State = new Map(); static Map last; static string session;
  static JavaScriptSerializer Json() { return new JavaScriptSerializer { MaxJsonLength = int.MaxValue, RecursionLimit = 200 }; }
  static void Put(byte[] a, byte[] b = null) { lock (Out) { Out.Write(a, 0, a.Length); if (b != null) Out.Write(b, 0, b.Length); Out.Flush(); } }
  static void Show() {
    var meta = new Map(last); lock (State) foreach (var x in State) meta[x.Key] = x.Value;
    Put(Encoding.UTF8.GetBytes(Json().Serialize(new Map { { "event", "ghost" }, { "data", new Map { { "session", session }, { "kind", "meta" }, { "meta", meta } } } }) + "\n"));
  }
  static byte[] Line(Stream s) { var m = new MemoryStream(); for (int c; (c = s.ReadByte()) >= 0;) { m.WriteByte((byte)c); if (c == '\n') break; } return m.ToArray(); }
  static object Get(Map m, string k) { object v; return m != null && m.TryGetValue(k, out v) ? v : null; }
  static void Main() {
    var p = Process.Start(new ProcessStartInfo(Environment.GetEnvironmentVariable("FILM_ENGINE")) { UseShellExecute = false, CreateNoWindow = true, RedirectStandardInput = true, RedirectStandardOutput = true });
    new Thread(() => { var i = Console.OpenStandardInput(); var b = new byte[65536]; for (int n; (n = i.Read(b, 0, b.Length)) > 0;) { p.StandardInput.BaseStream.Write(b, 0, n); p.StandardInput.BaseStream.Flush(); } p.StandardInput.Close(); }) { IsBackground = true }.Start();
    new Thread(() => { using (var r = new StreamReader(new TcpClient("127.0.0.1", int.Parse(Environment.GetEnvironmentVariable("FILM_FILL"))).GetStream(), Encoding.UTF8)) for (string t; (t = r.ReadLine()) != null;) { var now = Json().Deserialize<Map>(t); lock (State) foreach (var x in now) State[x.Key] = x.Value; if (last != null) Show(); } }) { IsBackground = true }.Start();
    var o = new BufferedStream(p.StandardOutput.BaseStream, 1 << 16);
    for (byte[] line; (line = Line(o)).Length > 0;) {
      var v = Json().Deserialize<Map>(Encoding.UTF8.GetString(line)); var d = Get(v, "data") as Map; byte[] px = null;
      if (Get(v, "bytes") != null) { px = new byte[Convert.ToInt32(v["bytes"])]; for (int at = 0, n; at < px.Length && (n = o.Read(px, at, px.Length - at)) > 0; at += n) { } }
      var kind = (string)Get(v, "event") == "ghost" ? Get(d, "kind") as string : null;
      if (kind == "meta") { session = (string)d["session"]; last = (Map)d["meta"]; Show(); }
      else if (kind != "plan" || State.Count == 0) Put(line, px);
    }
  }
}
