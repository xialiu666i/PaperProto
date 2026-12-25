using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;

namespace PaperProto.Windows.Controls;

/// <summary>简单的圆弧加载指示器（旋转动画）</summary>
public partial class Spinner : UserControl
{
    public Spinner()
    {
        InitializeComponent();
        IsVisibleChanged += (_, _) =>
        {
            if (IsVisible) Start();
            else Stop();
        };
    }

    private void Start()
    {
        var animation = new DoubleAnimation(0, 360, new Duration(TimeSpan.FromMilliseconds(850)))
        {
            RepeatBehavior = RepeatBehavior.Forever,
        };
        Rotation.BeginAnimation(RotateTransform.AngleProperty, animation);
    }

    private void Stop()
    {
        Rotation.BeginAnimation(RotateTransform.AngleProperty, null);
    }
}
