namespace AppThere.Rso.Shell.Tests;

public class FormValuesTests
{
    [Fact]
    public void Colors()
    {
        Assert.Equal("#FF8000", FormValues.ColorText(new FieldValue.Number(0xFF8000)));
        Assert.Equal(new FieldValue.Number(0x00FF00), FormValues.ParseColor("#00ff00"));
        Assert.Equal(new FieldValue.Empty(), FormValues.ParseColor(" "));
        Assert.Null(FormValues.ParseColor("green"));
    }

    [Fact]
    public void Choices()
    {
        ChoiceOption[] o = [new(0, "Left"), new(3, "Centre")];
        Assert.Equal(1, FormValues.ChoiceIndex(o, new FieldValue.Number(3)));
        Assert.Equal(-1, FormValues.ChoiceIndex(o, new FieldValue.Empty()));
        Assert.Equal(new FieldValue.Number(3), FormValues.Choice(o, 1));
        Assert.Equal(new FieldValue.Empty(), FormValues.Choice(o, -1));
    }

    [Fact]
    public void NumbersAndUnits()
    {
        Assert.Equal(new FieldValue.Number(3), FormValues.FromNumber(2.6, integer: true));
        Assert.Equal(new FieldValue.Empty(), FormValues.FromNumber(double.NaN, integer: false));
        var form = Assert.IsType<ShellAction.ShowForm>(Document.NewText().Invoke("writer.insert.table"));
        Assert.All(form.Form.Fields, f => Assert.False(string.IsNullOrEmpty(FormValues.Label(f))));
        Assert.Equal("Indent (cm)", FormValues.Label(new FormField("i", "Indent", new FieldKind.Length(0, 10), false)));
    }
}
