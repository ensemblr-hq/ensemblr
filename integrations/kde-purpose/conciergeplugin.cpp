// Purpose's Export job for Concierge: hands the shared URLs to
// `concierge-linux --share`, which opens the Share picker. The picker does the
// rest, so the job is done once the process has started.

#include <KPluginFactory>
#include <QDir>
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
        // CONCIERGE_LINUX is the build's setting: an absolute path (a Nix
        // build passes the app's store path) or a name to find on PATH.
        const QString configured = QStringLiteral(CONCIERGE_LINUX);
        const QString program = QDir::isAbsolutePath(configured) ? configured : QStandardPaths::findExecutable(configured);
        if (program.isEmpty()) {
            fail(QStringLiteral("Concierge isn't installed: %1 isn't on PATH.").arg(configured));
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
