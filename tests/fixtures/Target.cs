// A throwaway window for testing background input. It writes everything that happens to a log file.
using System; using System.Drawing; using System.IO; using System.Windows.Forms;
class Target : Form {
  static string log; static void Log(string s) { File.AppendAllText(log, s + "\n"); }
  Target() {
    Text = "Ghost test target"; Width = 640; Height = 460; StartPosition = FormStartPosition.Manual; Location = new Point(200, 200);
    var menu = new MenuStrip(); var file = new ToolStripMenuItem("File"); var save = new ToolStripMenuItem("Save", null, (s, e) => Log("save"), Keys.Control | Keys.S);
    file.DropDownItems.Add(save); menu.Items.Add(file); MainMenuStrip = menu;
    var box = new TextBox { Location = new Point(20, 50), Width = 300, AccessibleName = "Name" }; box.TextChanged += (s, e) => Log("text=" + box.Text);
    var ok = new Button { Location = new Point(20, 90), Text = "Apply", Width = 100 }; ok.Click += (s, e) => Log("apply");
    var check = new CheckBox { Location = new Point(140, 92), Text = "Enabled" }; check.CheckedChanged += (s, e) => Log("check=" + check.Checked);
    var combo = new ComboBox { Location = new Point(20, 130), DropDownStyle = ComboBoxStyle.DropDownList, AccessibleName = "Size" }; combo.Items.AddRange(new object[] { "Small", "Large" }); combo.SelectedIndexChanged += (s, e) => Log("size=" + combo.Text);
    var canvas = new Panel { Location = new Point(20, 180), Size = new Size(560, 200), BackColor = Color.WhiteSmoke }; bool down = false; Point last = Point.Empty; int moves = 0;
    canvas.MouseDown += (s, e) => { down = true; last = e.Location; moves = 0; Log("down " + e.Button + " " + e.X + "," + e.Y); };
    canvas.MouseMove += (s, e) => { if (down) { moves++; using (var g = canvas.CreateGraphics()) g.DrawLine(Pens.Black, last, e.Location); last = e.Location; } };
    canvas.MouseUp += (s, e) => { down = false; Log("up " + e.X + "," + e.Y + " moves=" + (moves > 10)); };
    Controls.AddRange(new Control[] { box, ok, check, combo, canvas, menu });
    Activated += (s, e) => Log("ACTIVATED");
  }
  protected override bool ShowWithoutActivation { get { return true; } }
  [STAThread] static void Main(string[] a) {
    log = a[0]; Application.EnableVisualStyles();
    if (a.Length > 1) { var c = new Target(); c.Text = "Ghost test cover"; c.Controls.Clear(); c.BackColor = Color.SlateGray; c.Bounds = new Rectangle(150, 150, 760, 580); var t = new Timer { Interval = 45000 }; t.Tick += (s, e) => Application.Exit(); t.Start(); Application.Run(c); return; }
    var q = new Timer { Interval = 60000 }; q.Tick += (s, e) => Application.Exit(); q.Start();
    Application.Run(new Target());
  }
}
