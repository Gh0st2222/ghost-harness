// The small program in the "works in your apps" picture. It only exists for that picture.
using System; using System.Drawing; using System.Windows.Forms;
class HarbourLog : Form {
  static readonly Color Ink = Color.FromArgb(24, 38, 46), Line = Color.FromArgb(206, 214, 214);
  Label Small(string t, int x, int y) { return new Label { Text = t, Location = new Point(x, y), AutoSize = true, ForeColor = Color.FromArgb(92, 108, 114) }; }
  HarbourLog() {
    Text = "Harbour log"; ClientSize = new Size(880, 560); StartPosition = FormStartPosition.Manual; Location = new Point(200, 200);
    BackColor = Color.White; ForeColor = Ink; Font = new Font("Segoe UI", 11f);
    var head = new Label { Text = "Arrivals", Font = new Font("Segoe UI Semibold", 21f), Location = new Point(28, 20), AutoSize = true };
    var boat = new TextBox { Location = new Point(34, 104), Width = 250, AccessibleName = "Boat" };
    var berth = new TextBox { Location = new Point(304, 104), Width = 120, AccessibleName = "Berth" };
    var time = new TextBox { Location = new Point(444, 104), Width = 120, AccessibleName = "Arrival" };
    var add = new Button { Text = "Add arrival", Location = new Point(586, 100), Size = new Size(150, 36), FlatStyle = FlatStyle.Flat, BackColor = Color.FromArgb(20, 92, 104), ForeColor = Color.White };
    add.FlatAppearance.BorderSize = 0;
    var list = new ListView { Location = new Point(34, 166), Size = new Size(812, 360), View = View.Details, FullRowSelect = true, BorderStyle = BorderStyle.FixedSingle, AccessibleName = "Arrivals", HeaderStyle = ColumnHeaderStyle.Nonclickable };
    list.Columns.Add("Boat", 330); list.Columns.Add("Berth", 160); list.Columns.Add("Arrival", 300);
    foreach (var r in new[] { new[] { "Zeemeeuw", "A4", "07:15" }, new[] { "Morgenster", "B1", "08:40" }, new[] { "Twee Gebroeders", "A7", "09:05" } }) list.Items.Add(new ListViewItem(r));
    add.Click += (s, e) => { list.Items.Add(new ListViewItem(new[] { boat.Text, berth.Text, time.Text })); boat.Text = berth.Text = time.Text = ""; };
    Controls.AddRange(new Control[] { boat, berth, time, add, list, head, Small("Boat", 31, 78), Small("Berth", 301, 78), Small("Arrival", 441, 78) });
  }
  protected override bool ShowWithoutActivation { get { return true; } }
  [STAThread] static void Main() {
    Application.EnableVisualStyles(); var quit = new Timer { Interval = 60000 }; quit.Tick += (s, e) => Application.Exit(); quit.Start(); Application.Run(new HarbourLog());
  }
}
