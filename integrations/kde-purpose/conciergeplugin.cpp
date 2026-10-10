// Purpose's Export job for Concierge: hands the shared URLs to
// `concierge-linux --share`, which opens the Share picker. The picker does the
// rest, so the job is done once the process has started.

#include <KPluginFactory>
#include <QJsonArray>
#include <QProcess>
#include <QStandardPaths>
#include <QStringList>
#include <QTimer>
#include <purpose/pluginbase.h>

class ConciergeJob : public Purpose::Job
{
    Q_OBJECT
public:
    explicit ConciergeJob(QObject *parent)
        : Purpose::Job(parent)
    {
    }

    void start() override
    {
        // Purpose expects the result after start() returns, not inside it.
        QTimer::singleShot(0, this, &ConciergeJob::share);
    }

private:
    void share()
    {
        const QString program = QStandardPaths::findExecutable(QStringLiteral("concierge-linux"));
        if (program.isEmpty()) {
            fail(QStringLiteral("Concierge isn't installed: concierge-linux isn't on PATH."));
            return;
        }

        // Each URL is its own argument and nothing goes through a shell.
        // concierge-linux decodes the file:// URLs itself.
        QStringList arguments{QStringLiteral("--share")};
        const QJsonArray urls = data().value(QLatin1String("urls")).toArray();
        for (const QJsonValue &url : urls) {
            arguments << url.toString();
        }

        if (!QProcess::startDetached(program, arguments)) {
            fail(QStringLiteral("Concierge didn't start: %1 couldn't be run.").arg(program));
            return;
        }

        setOutput({{QStringLiteral("url"), QString()}});
        emitResult();
    }

    void fail(const QString &message)
    {
        setError(KJob::UserDefinedError + 1);
        setErrorText(message);
        setOutput({{QStringLiteral("url"), QString()}});
        emitResult();
    }
};

class ConciergePlugin : public Purpose::PluginBase
{
    Q_OBJECT
public:
    using PluginBase::PluginBase;

    Purpose::Job *createJob() const override
    {
        return new ConciergeJob(nullptr);
    }
};

K_PLUGIN_CLASS_WITH_JSON(ConciergePlugin, "conciergeplugin.json")

#include "conciergeplugin.moc"
